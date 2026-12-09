//! The report stream (Story 3.2): `AgentReports.Report` over gRPC on the agent port. The cluster comes
//! from the connection's client certificate; each write checks again that it is still admitted.

use std::time::Duration;

use agent_proto::{
    port::REPORT_LIMIT,
    v1::{
        Report, ReportReceipt,
        agent_reports_server::{AgentReports, AgentReportsServer},
        report::Kind,
    },
};
use tonic::{Request, Response, Status, Streaming};
use uuid::Uuid;

use super::{
    Error, Gateway,
    enrol::Peer,
    running::{self, Scope},
    store,
};

/// Three missed heartbeats (one every 30 s) end a silent stream, so it holds no task for ever.
const SILENCE_LIMIT: Duration = Duration::from_secs(90);

/// The tonic service of the agent port; `listener` routes `/armoury.agent.v1.AgentReports/*` here.
pub fn service(gateway: Gateway) -> AgentReportsServer<Reports> {
    AgentReportsServer::new(Reports { gateway }).max_decoding_message_size(REPORT_LIMIT)
}

#[derive(Debug)]
pub struct Reports {
    gateway: Gateway,
}

/// The certificate of the stream: its cluster and generation.
#[derive(Clone, Copy, Debug)]
struct Caller {
    cluster: Uuid,
    generation: i64,
}

fn internal(error: &Error) -> Status {
    tracing::error!(%error, "an agent report failed");
    Status::internal("the report was not stored")
}

const REFUSED: &str = "the certificate is revoked or of an earlier generation";

#[tonic::async_trait]
impl AgentReports for Reports {
    async fn report(
        &self,
        request: Request<Streaming<Report>>,
    ) -> Result<Response<ReportReceipt>, Status> {
        let peer = request.extensions().get::<Peer>().copied();
        let Some((cluster, generation)) = peer.and_then(|peer| peer.0) else {
            return Err(Status::unauthenticated(
                "a report needs a client certificate",
            ));
        };
        let caller = Caller {
            cluster,
            generation,
        };
        let mut sql = self
            .gateway
            .pool
            .acquire()
            .await
            .map_err(|error| internal(&error.into()))?;
        if !store::admitted(&mut sql, cluster, generation)
            .await
            .map_err(|error| internal(&error))?
        {
            return Err(Status::permission_denied(REFUSED));
        }
        drop(sql);
        let mut stream = request.into_inner();
        loop {
            let next = tokio::time::timeout(SILENCE_LIMIT, stream.message()).await;
            let report = match next {
                Ok(Ok(Some(report))) => report,
                Ok(Ok(None)) => break,
                Ok(Err(status)) => {
                    tracing::info!(cluster_id = %cluster, %status, "an agent report stream broke off");
                    return Err(status);
                }
                Err(_) => return Err(Status::deadline_exceeded("no report or heartbeat in 90 s")),
            };
            self.gateway.store(caller, report).await?;
        }
        Ok(Response::new(ReportReceipt::default()))
    }
}

impl Gateway {
    /// Stores one report in its own transaction, after the cluster row lock shows it still admitted.
    async fn store(&self, caller: Caller, report: Report) -> Result<(), Status> {
        let Some(kind) = report.kind else {
            return Err(Status::invalid_argument("a report without a kind"));
        };
        let invalid = |error: running::Invalid| Status::invalid_argument(error.0);
        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(|error| internal(&error.into()))?;
        // The lock orders this write and a revocation, so nothing is stored after a revocation.
        let current = store::lock(&mut transaction, caller.cluster)
            .await
            .map_err(|error| internal(&error))?;
        if !current
            .is_some_and(|row| row.state == "enrolled" && row.generation == caller.generation)
        {
            tracing::info!(cluster_id = %caller.cluster, "a report stream of a refused certificate ended");
            return Err(Status::permission_denied(REFUSED));
        }
        let written = match kind {
            Kind::Snapshot(snapshot) => {
                let seen = running::sightings(&snapshot.pods).map_err(invalid)?;
                running::apply(&mut transaction, caller.cluster, Scope::Cluster, &seen).await
            }
            Kind::Delta(delta) => {
                if delta.removed_pod_uids.iter().any(|uid| uid.contains('\0')) {
                    return Err(invalid(running::Invalid("a text holds NUL")));
                }
                let seen = running::sightings(&delta.upserted).map_err(invalid)?;
                let mut pods: Vec<String> = delta
                    .upserted
                    .iter()
                    .map(|pod| pod.pod_uid.clone())
                    .collect();
                pods.extend(delta.removed_pod_uids);
                running::apply(&mut transaction, caller.cluster, Scope::Pods(&pods), &seen).await
            }
            Kind::Heartbeat(_) => running::heartbeat(&mut transaction, caller.cluster).await,
        };
        written.map_err(|error| internal(&error))?;
        transaction
            .commit()
            .await
            .map_err(|error| internal(&error.into()))
    }
}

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
    running::{self, Scope, Sighting},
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

/// What a valid report writes: rows (`pods` is `None` for a snapshot of the whole cluster) or a heartbeat.
enum Write {
    Rows {
        seen: Vec<Sighting>,
        pods: Option<Vec<String>>,
    },
    Heartbeat,
}

fn internal(cluster: Uuid, error: &Error) -> Status {
    tracing::error!(%error, cluster_id = %cluster, "an agent report failed");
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
            .map_err(|error| internal(cluster, &error.into()))?;
        if !store::admitted(&mut sql, cluster, generation)
            .await
            .map_err(|error| internal(cluster, &error))?
        {
            return Err(Status::permission_denied(REFUSED));
        }
        drop(sql);
        let mut stream = request.into_inner();
        let mut snapshot_seen = false;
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
            // The protocol (`agent.proto`): a delta changes the snapshot that opened its stream.
            match report.kind {
                Some(Kind::Snapshot(_)) => snapshot_seen = true,
                Some(Kind::Delta(_)) if !snapshot_seen => {
                    return Err(Status::failed_precondition("a delta before the snapshot"));
                }
                _ => {}
            }
            self.gateway.store(caller, report).await?;
        }
        Ok(Response::new(ReportReceipt::default()))
    }
}

/// The rows of a report, checked before any connection is taken.
fn validated(kind: Kind) -> Result<Write, running::Invalid> {
    Ok(match kind {
        Kind::Snapshot(snapshot) => Write::Rows {
            seen: running::sightings(&snapshot.pods)?,
            pods: None,
        },
        Kind::Delta(delta) => {
            running::pod_uids(&delta.removed_pod_uids)?;
            let seen = running::sightings(&delta.upserted)?;
            let mut pods: Vec<String> = delta
                .upserted
                .iter()
                .map(|pod| pod.pod_uid.clone())
                .collect();
            pods.extend(delta.removed_pod_uids);
            Write::Rows {
                seen,
                pods: Some(pods),
            }
        }
        Kind::Heartbeat(_) => Write::Heartbeat,
    })
}

impl Gateway {
    /// Stores one report in its own transaction, after the cluster row lock shows it still admitted.
    async fn store(&self, caller: Caller, report: Report) -> Result<(), Status> {
        let Some(kind) = report.kind else {
            return Err(Status::invalid_argument("a report without a kind"));
        };
        let write = validated(kind).map_err(|error| Status::invalid_argument(error.0))?;
        let internal = |error: Error| internal(caller.cluster, &error);
        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(|error| internal(error.into()))?;
        // The lock orders this write and a revocation, so nothing is stored after a revocation.
        let current = store::lock(&mut transaction, caller.cluster)
            .await
            .map_err(internal)?;
        if !current.is_some_and(|row| row.admits(caller.generation)) {
            tracing::info!(cluster_id = %caller.cluster, "a report stream of a refused certificate ended");
            return Err(Status::permission_denied(REFUSED));
        }
        let written = match &write {
            Write::Rows { seen, pods } => {
                let scope = pods.as_deref().map_or(Scope::Cluster, Scope::Pods);
                running::apply(&mut transaction, caller.cluster, scope, seen).await
            }
            Write::Heartbeat => running::heartbeat(&mut transaction, caller.cluster).await,
        };
        written.map_err(internal)?;
        transaction
            .commit()
            .await
            .map_err(|error| internal(error.into()))
    }
}

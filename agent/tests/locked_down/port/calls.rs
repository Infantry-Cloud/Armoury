//! The calls of the fake agent port: enrolment with the test CA, and one long-poll report.
//! `ReportRequest` and `ReportResponse` are read from `agent.proto` at run time.

use std::sync::{Arc, atomic::Ordering};

use agent_proto::{
    port::PROTOBUF,
    v1::{EnrollRequest, IdentityResponse, Report},
};
use axum::{
    Extension,
    body::Bytes,
    extract::State,
    http::{StatusCode, header::CONTENT_TYPE},
    response::{IntoResponse, Response},
};
use prost::Message;
use prost_reflect::{DescriptorPool, DynamicMessage, Value};

use super::{Event, Peer, Reported, Shared};

const PACKAGE: &str = "armoury.agent.v1";

/// The messages of `agent.proto`; `None` when the file does not compile.
pub(super) fn messages() -> Option<DescriptorPool> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../proto");
    let mut compiler = protox::Compiler::new([root]).ok()?;
    compiler.open_file("agent/v1/agent.proto").ok()?;
    Some(compiler.descriptor_pool())
}

fn protobuf(body: Vec<u8>) -> Response {
    ([(CONTENT_TYPE, PROTOBUF)], body).into_response()
}

pub(super) async fn enrol(State(shared): State<Arc<Shared>>, body: Bytes) -> Response {
    let Ok(request) = EnrollRequest::decode(body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Ok(certificate_der) = shared.agents.sign(&request.csr_der) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let _ = shared.events.send(Event::Enrolled {
        token: request.token,
    });
    let issued = IdentityResponse {
        certificate_der,
        ca_der: shared.returned_ca.clone(),
        // 2100-01-01: the agent only logs it.
        not_after: 4_102_444_800,
        ..Default::default()
    };
    protobuf(issued.encode_to_vec())
}

/// One long-poll report: `ReportRequest { session, report }`, answered by `ReportResponse { session }`.
pub(super) async fn reports(
    State(shared): State<Arc<Shared>>,
    Extension(Peer(certificate)): Extension<Peer>,
    body: Bytes,
) -> Response {
    let Some(certificate_der) = certificate else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let message = |name: &str| {
        let pool = shared.messages.as_ref()?;
        pool.get_message_by_name(&format!("{PACKAGE}.{name}"))
    };
    let (Some(request), Some(response)) = (message("ReportRequest"), message("ReportResponse"))
    else {
        return StatusCode::NOT_IMPLEMENTED.into_response();
    };
    let Ok(request) = DynamicMessage::decode(request, body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let session = request
        .get_field_by_name("session")
        .and_then(|value| value.as_str().map(str::to_owned));
    let report = request
        .get_field_by_name("report")
        .and_then(|value| value.as_message().map(Message::encode_to_vec))
        .and_then(|bytes| Report::decode(bytes.as_slice()).ok())
        .and_then(|report| report.kind);
    let (Some(session), Some(kind)) = (session, report) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let _ = shared.events.send(Event::Report(Reported {
        session: session.clone(),
        kind,
        certificate_der,
    }));
    let failed = shared.fail_next.swap(0, Ordering::SeqCst);
    if let Ok(status) = StatusCode::from_u16(failed) {
        return status.into_response();
    }
    let session = match session.is_empty() {
        true => format!(
            "session-{}",
            shared.sessions.fetch_add(1, Ordering::SeqCst) + 1
        ),
        false => session,
    };
    let mut answer = DynamicMessage::new(response);
    if answer
        .try_set_field_by_name("session", Value::String(session))
        .is_err()
    {
        return StatusCode::NOT_IMPLEMENTED.into_response();
    }
    protobuf(answer.encode_to_vec())
}

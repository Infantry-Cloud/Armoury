//! Story 2.2 helpers: connection requests as an admin, connection bodies, waiting for a status and
//! for the enumeration job.

use std::time::Duration;

use serde_json::{Value, json};
use sqlx::{PgConnection, query, query_scalar};

use super::{Response, Server, TestResult, auth::COOKIE, becomes_true};

pub const CONNECTIONS: &str = "/api/v1/connections";
pub const TEST: &str = "/api/v1/connections/test";
/// How long an enumeration of a stub registry may take.
// NOTE: a 300-repository run took over 60 s when each test-DB statement crossed a slow port-forward (DW-119).
pub const ENUMERATES_WITHIN: Duration = Duration::from_secs(180);

/// A connection body; `credentials` is `{username, password}` or null.
pub fn body(
    url: &str,
    auth_type: &str,
    mode: &str,
    repositories: &[&str],
    credentials: Value,
) -> Value {
    let mut body = json!({ "url": url, "auth_type": auth_type, "discovery_mode": mode });
    if !repositories.is_empty() {
        body["repositories"] = json!(repositories);
    }
    if !credentials.is_null() {
        body["credentials"] = credentials;
    }
    body
}

pub fn basic(user: &str, password: &str) -> Value {
    json!({ "username": user, "password": password })
}

impl Server {
    /// A JSON request with the session cookie `cookie`.
    pub fn json_call(
        &self,
        cookie: &str,
        method: &str,
        path: &str,
        body: &Value,
    ) -> TestResult<Response> {
        let cookie = format!("{COOKIE}={cookie}");
        let text = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        self.send(
            method,
            path,
            &[("Cookie", &cookie), ("Content-Type", "application/json")],
            &text,
        )
    }

    /// The connection `id` as `listConnections` shows it.
    pub fn connection(&self, cookie: &str, id: &str) -> TestResult<Value> {
        let response = self.json_call(cookie, "GET", CONNECTIONS, &Value::Null)?;
        assert_eq!(response.status, 200, "list: {}", response.body);
        let list = response.json()?;
        let items = list["items"].as_array().cloned().unwrap_or_default();
        items
            .into_iter()
            .find(|item| item["id"] == id)
            .ok_or_else(|| format!("no connection {id} in {list}").into())
    }

    /// Creates a connection and gives its ID; an error unless the answer is 201.
    pub fn create_connection(&self, cookie: &str, body: &Value) -> TestResult<String> {
        let response = self.json_call(cookie, "POST", CONNECTIONS, body)?;
        if response.status != 201 {
            return Err(format!("create answered {}: {}", response.status, response.body).into());
        }
        Ok(response.json()?["id"]
            .as_str()
            .unwrap_or_default()
            .to_owned())
    }

    /// Waits until the connection has `status`; gives it then.
    pub fn wait_for_status(&self, cookie: &str, id: &str, status: &str) -> TestResult<Value> {
        let mut seen = Value::Null;
        let reached = becomes_true(ENUMERATES_WITHIN, || {
            seen = self.connection(cookie, id)?;
            Ok(seen["status"] == status)
        })?;
        if !reached {
            return Err(format!("connection {id} is not {status}: {seen}\n{}", self.log()).into());
        }
        Ok(seen)
    }
}

/// Makes the waiting enumeration job due now, instead of after its backoff.
pub async fn run_jobs_now(sql: &mut PgConnection) -> TestResult {
    query(
        "UPDATE river.river_job SET state = 'available', scheduled_at = now() \
         WHERE kind = 'inventory.enumerate' AND state IN ('retryable', 'scheduled')",
    )
    .execute(sql)
    .await?;
    Ok(())
}

/// Polls until the job is `retryable` after `attempt` attempts.
pub async fn job_waits(sql: &mut PgConnection, attempt: i32) -> TestResult<bool> {
    for _ in 0..240 {
        let waiting: i64 = query_scalar(
            "SELECT count(*) FROM river.river_job WHERE kind = 'inventory.enumerate' \
             AND state = 'retryable' AND attempt = $1",
        )
        .bind(attempt)
        .fetch_one(&mut *sql)
        .await?;
        if waiting == 1 {
            return Ok(true);
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    Ok(false)
}

/// Seconds from the last error to the next retry that the connection shows.
pub fn retry_wait(connection: &Value) -> TestResult<i64> {
    let at = |field: &str| -> TestResult<i64> {
        let text = connection[field]
            .as_str()
            .ok_or_else(|| format!("no {field}: {connection}"))?;
        Ok(text.parse::<jiff::Timestamp>()?.as_second())
    };
    let error_at = connection["last_error"]["at"]
        .as_str()
        .ok_or("no last_error.at")?;
    Ok(at("next_retry_at")? - error_at.parse::<jiff::Timestamp>()?.as_second())
}

//! Sign-in requests and session cookies of the Story 1.3 acceptance tests.

use serde_json::json;

use super::{Response, Server, TestResult};

pub const COOKIE: &str = "armoury_session";
pub const SESSIONS: &str = "/api/v1/sessions";
pub const CURRENT_SESSION: &str = "/api/v1/sessions/current";
pub const ME: &str = "/api/v1/me";

/// One `Set-Cookie` header: the name, the value and the attributes in lower case.
#[derive(Debug)]
pub struct SetCookie {
    pub name: String,
    pub value: String,
    pub attributes: Vec<String>,
}

impl SetCookie {
    pub fn has(&self, attribute: &str) -> bool {
        self.attributes
            .iter()
            .any(|candidate| candidate == attribute)
    }
}

impl Server {
    /// `POST /api/v1/sessions` with a JSON body.
    pub fn sign_in(&self, username: &str, password: &str) -> TestResult<Response> {
        let body = json!({ "username": username, "password": password }).to_string();
        self.post_json(SESSIONS, &body, &[])
    }

    pub fn post_json(
        &self,
        path: &str,
        body: &str,
        headers: &[(&str, &str)],
    ) -> TestResult<Response> {
        let mut all = vec![("Content-Type", "application/json")];
        all.extend_from_slice(headers);
        self.send("POST", path, &all, body)
    }

    /// A request that carries the session cookie `value`.
    pub fn with_session(&self, method: &str, path: &str, value: &str) -> TestResult<Response> {
        let cookie = format!("{COOKIE}={value}");
        self.send(method, path, &[("Cookie", &cookie)], "")
    }

    /// Signs in and returns the session cookie value; an error unless the answer is 201.
    pub fn session(&self, username: &str, password: &str) -> TestResult<String> {
        let response = self.sign_in(username, password)?;
        if response.status != 201 {
            return Err(format!("sign-in answered {}: {}", response.status, response.body).into());
        }
        Ok(response.session_cookie()?.value)
    }
}

impl Response {
    /// The one `Set-Cookie` header of the session cookie.
    pub fn session_cookie(&self) -> TestResult<SetCookie> {
        self.cookie(COOKIE)
    }

    /// The one `Set-Cookie` header of the cookie `name`.
    pub fn cookie(&self, name: &str) -> TestResult<SetCookie> {
        let mut cookies: Vec<SetCookie> = self
            .header_values("set-cookie")
            .into_iter()
            .map(parse_set_cookie)
            .filter(|cookie| cookie.name == name)
            .collect();
        match (cookies.pop(), cookies.is_empty()) {
            (Some(cookie), true) => Ok(cookie),
            _ => Err(format!(
                "expected one Set-Cookie for {name}, got {:?} (status {})",
                self.header_values("set-cookie"),
                self.status
            )
            .into()),
        }
    }

    /// Asserts the 401 envelope that a request without a valid session gets.
    pub fn assert_unauthenticated(&self, what: &str) -> TestResult {
        assert_eq!(self.status, 401, "{what}: {}", self.body);
        let (code, message) = self.error()?;
        assert_eq!(code, "unauthenticated", "{what}: {}", self.body);
        assert!(!message.is_empty(), "{what}: the envelope has a message");
        Ok(())
    }

    /// Asserts the error code of a refused sign-in.
    pub fn assert_refused(&self, status: u16, code: &str, what: &str) -> TestResult {
        assert_eq!(self.status, status, "{what}: {}", self.body);
        assert_eq!(self.error()?.0, code, "{what}: {}", self.body);
        assert!(
            self.header_values("set-cookie").is_empty(),
            "{what}: a refused sign-in sets no cookie"
        );
        Ok(())
    }
}

pub fn parse_set_cookie(header: &str) -> SetCookie {
    let mut parts = header.split(';').map(str::trim);
    let (name, value) = parts
        .next()
        .and_then(|pair| pair.split_once('='))
        .unwrap_or_default();
    SetCookie {
        name: name.to_owned(),
        value: value.to_owned(),
        attributes: parts
            .filter(|part| !part.is_empty())
            .map(str::to_ascii_lowercase)
            .collect(),
    }
}

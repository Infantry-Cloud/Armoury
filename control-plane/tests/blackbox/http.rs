//! The HTTP/1.1 client of the black-box tests: one request per connection, a binary body or only
//! its head, and the parsed answer with its error envelope.

use std::{
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};

use super::{Server, TestResult};

/// How long a read of an answer may wait.
const READ_WAIT: Duration = Duration::from_secs(30);

impl Server {
    pub fn get(&self, path: &str) -> TestResult<Response> {
        self.request("GET", path)
    }

    /// One HTTP/1.1 request on a new connection.
    pub fn request(&self, method: &str, path: &str) -> TestResult<Response> {
        self.send(method, path, &[], "")
    }

    /// One HTTP/1.1 request with extra headers and a body, on a new connection.
    pub fn send(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> TestResult<Response> {
        self.send_bytes(method, path, headers, body.as_bytes())
    }

    /// One HTTP/1.1 request with a binary body, on a new connection.
    pub fn send_bytes(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> TestResult<Response> {
        let mut stream = self.open(method, path, headers, body.len() as u64)?;
        stream.write_all(body)?;
        answer(stream, &format!("{method} {path}"))
    }

    /// One request whose body goes only when the server asks for it (`Expect: 100-continue`); an
    /// answer before that is final, so a refusal never meets a half-sent body.
    pub fn send_on_continue(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> TestResult<Response> {
        self.send_on_continue_within(method, path, headers, body, READ_WAIT)
    }

    /// `send_on_continue`, waiting up to `wait` for each read of the answer.
    pub fn send_on_continue_within(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &[u8],
        wait: Duration,
    ) -> TestResult<Response> {
        let mut all = headers.to_vec();
        all.push(("Expect", "100-continue"));
        let mut stream = self.open(method, path, &all, body.len() as u64)?;
        stream.set_read_timeout(Some(wait))?;
        let what = format!("{method} {path}");
        let head = read_head(&mut stream)?;
        if head.starts_with("HTTP/1.1 100 ") {
            stream.write_all(body)?;
            return answer(stream, &what);
        }
        let mut rest = String::new();
        stream.read_to_string(&mut rest)?;
        parse(&(head + &rest), &what)
    }

    /// One request whose body has no declared length: it goes in chunks, until the server closes.
    pub fn send_chunked(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> TestResult<Response> {
        let mut stream = TcpStream::connect_timeout(&self.addr, Duration::from_secs(5))?;
        stream.set_read_timeout(Some(READ_WAIT))?;
        let mut head = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n"
        );
        for (name, value) in headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        write!(stream, "{head}\r\n")?;
        let mut writer = stream.try_clone()?;
        let mut sent = Vec::with_capacity(body.len() + 1024);
        for chunk in body.chunks(1 << 16) {
            write!(sent, "{:x}\r\n", chunk.len())?;
            sent.extend_from_slice(chunk);
            sent.extend_from_slice(b"\r\n");
        }
        sent.extend_from_slice(b"0\r\n\r\n");
        // NOTE: a server that refuses the body closes while it is sent, so a failed write is no failure.
        let writing = std::thread::spawn(move || writer.write_all(&sent));
        let answered = answer(stream, &format!("{method} {path}"));
        let _ = writing.join();
        answered
    }

    /// A new connection with only the request head sent; the caller writes `length` body bytes.
    pub fn open(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        length: u64,
    ) -> TestResult<TcpStream> {
        let mut stream = TcpStream::connect_timeout(&self.addr, Duration::from_secs(5))?;
        stream.set_read_timeout(Some(READ_WAIT))?;
        let mut head = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: {length}\r\n"
        );
        for (name, value) in headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        write!(stream, "{head}\r\n")?;
        Ok(stream)
    }
}

#[derive(Debug)]
pub struct Response {
    pub status: u16,
    /// Header names in lower case, in the order received.
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Response {
    /// Every value of the header `name` (lower case).
    pub fn header_values(&self, name: &str) -> Vec<&str> {
        self.headers
            .iter()
            .filter(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
            .collect()
    }

    pub fn json(&self) -> TestResult<serde_json::Value> {
        Ok(serde_json::from_str(&self.body)?)
    }

    /// `error.code` and `error.message` of the error envelope.
    pub fn error(&self) -> TestResult<(String, String)> {
        let json = self.json()?;
        let field = |name: &str| json["error"][name].as_str().map(str::to_owned);
        field("code")
            .zip(field("message"))
            .ok_or_else(|| format!("not an error envelope: {}", self.body).into())
    }
}

/// Reads the whole answer of the request `what` on `stream`.
pub fn answer(mut stream: TcpStream, what: &str) -> TestResult<Response> {
    let mut raw = String::new();
    stream.read_to_string(&mut raw)?;
    parse(&raw, what)
}

/// The head of one answer on `stream`, up to its blank line.
fn read_head(stream: &mut TcpStream) -> TestResult<String> {
    let mut head = Vec::new();
    let mut byte = [0_u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte)? == 0 {
            break;
        }
        head.push(byte[0]);
    }
    Ok(String::from_utf8(head)?)
}

fn parse(raw: &str, what: &str) -> TestResult<Response> {
    let (head, body) = raw
        .split_once("\r\n\r\n")
        .ok_or_else(|| format!("no HTTP response to {what}: {raw:?}"))?;
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| format!("no HTTP status in {head:?}"))?;
    let headers: Vec<(String, String)> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect();
    let chunked = headers
        .iter()
        .any(|(name, value)| name == "transfer-encoding" && value.eq_ignore_ascii_case("chunked"));
    Ok(Response {
        status,
        headers,
        body: if chunked {
            dechunk(body)
        } else {
            body.to_owned()
        },
    })
}

fn dechunk(body: &str) -> String {
    let mut rest = body;
    let mut text = String::new();
    while let Some((size, tail)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
        if size == 0 || tail.len() < size {
            break;
        }
        text.push_str(&tail[..size]);
        rest = tail[size..].trim_start_matches("\r\n");
    }
    text
}

//! The agent's settings from its environment (Helm values `agent.*`); `Debug` never shows the token
//! or the proxy's credentials. A value that cannot work refuses the start and names its variable.

use std::sync::Arc;

use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::header::HeaderValue;
use rustls::{
    RootCertStore,
    pki_types::{CertificateDer, pem::PemObject},
};

use super::Error;

pub const ADDRESS: &str = "ARMOURY_CONTROL_PLANE_ADDRESS";
pub const TOKEN: &str = "ARMOURY_ENROLLMENT_TOKEN";
const SECRET: &str = "ARMOURY_IDENTITY_SECRET";
const TRANSPORT: &str = "ARMOURY_AGENT_TRANSPORT";
const PROXY_URL: &str = "ARMOURY_PROXY_URL";
const CA_FILE: &str = "ARMOURY_CONTROL_PLANE_CA_FILE";

/// How reports reach the agent port (`agent.transport`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    /// gRPC first at each reconnect, HTTPS long-poll at once when gRPC fails.
    Auto,
    Grpc,
    LongPoll,
}

/// An HTTP `CONNECT` proxy (`agent.proxy.url`): every call to the agent port tunnels through it.
#[derive(Clone)]
pub struct Proxy {
    /// `host:port` of the proxy.
    pub authority: String,
    /// `Basic <user:password>` from the URL's user info.
    pub authorization: Option<HeaderValue>,
}

impl std::fmt::Debug for Proxy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Proxy")
            .field("authority", &self.authority)
            .field(
                "authorization",
                &self.authorization.as_ref().map(|_| "[set]"),
            )
            .finish()
    }
}

/// How the agent leaves its network: the proxy, and the CA bundle that replaces the built-in CA
/// as the anchor of the server chain (`agent.controlPlane.caBundle`, DW-115).
#[derive(Clone, Debug, Default)]
pub struct Egress {
    pub proxy: Option<Proxy>,
    pub bundle: Option<Arc<[CertificateDer<'static>]>>,
}

#[derive(Clone)]
pub struct Settings {
    /// `host:port` of the agent port; `None` until the chart sets `agent.controlPlane.address`.
    pub address: Option<String>,
    pub(super) token: Option<String>,
    pub secret: String,
    pub transport: Transport,
    pub egress: Egress,
}

impl std::fmt::Debug for Settings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Settings")
            .field("address", &self.address)
            .field("token", &self.token.as_ref().map(|_| "[set]"))
            .field("secret", &self.secret)
            .field("transport", &self.transport)
            .field("egress", &self.egress)
            .finish()
    }
}

impl Settings {
    pub fn from_env() -> Result<Self, Error> {
        let read = |name| {
            std::env::var(name)
                .ok()
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        Ok(Self {
            address: read(ADDRESS),
            token: read(TOKEN),
            secret: read(SECRET).unwrap_or_else(|| "armoury-agent-credentials".to_owned()),
            transport: transport(read(TRANSPORT).as_deref())?,
            egress: Egress {
                proxy: read(PROXY_URL).as_deref().map(proxy).transpose()?,
                bundle: read(CA_FILE).as_deref().map(bundle).transpose()?,
            },
        })
    }
}

fn transport(value: Option<&str>) -> Result<Transport, Error> {
    match value {
        None | Some("auto") => Ok(Transport::Auto),
        Some("grpc") => Ok(Transport::Grpc),
        Some("long-poll") => Ok(Transport::LongPoll),
        Some(other) => Err(Error::Setting {
            name: TRANSPORT,
            value: other.to_owned(),
            rule: "auto, grpc or long-poll",
        }),
    }
}

/// `http://[user:password@]host[:port]`; no `https://` proxy and no path.
fn proxy(value: &str) -> Result<Proxy, Error> {
    let invalid = |rule| Error::SecretSetting {
        name: PROXY_URL,
        rule,
    };
    let url = reqwest::Url::parse(value).map_err(|_| invalid("a URL like http://host:3128"))?;
    if url.scheme() != "http" {
        return Err(invalid(
            "an http:// URL: the proxy carries a CONNECT tunnel",
        ));
    }
    if !matches!(url.path(), "" | "/") || url.query().is_some() || url.fragment().is_some() {
        return Err(invalid("a URL without a path or query"));
    }
    let (Some(host), Some(port)) = (url.host_str(), url.port_or_known_default()) else {
        return Err(invalid("a URL that names the proxy's host"));
    };
    let decoded = |text: &str| {
        let bytes = percent_encoding::percent_decode_str(text).collect::<Vec<u8>>();
        String::from_utf8(bytes).map_err(|_| invalid("user info in UTF-8"))
    };
    let authorization = match (url.username(), url.password()) {
        ("", None) => None,
        (user, password) => {
            let pair = format!("{}:{}", decoded(user)?, decoded(password.unwrap_or(""))?);
            let mut header = HeaderValue::from_str(&format!("Basic {}", STANDARD.encode(pair)))
                .map_err(|_| invalid("user info that fits a header"))?;
            header.set_sensitive(true);
            Some(header)
        }
    };
    Ok(Proxy {
        authority: format!("{host}:{port}"),
        authorization,
    })
}

/// The PEM certificates of the file at `path`; at least one, each a valid trust anchor.
fn bundle(path: &str) -> Result<Arc<[CertificateDer<'static>]>, Error> {
    let failed = |reason: String| Error::SettingFile {
        name: CA_FILE,
        path: path.to_owned(),
        reason,
    };
    let pem = std::fs::read(path).map_err(|error| failed(error.to_string()))?;
    let certificates: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(&pem)
        .collect::<Result<_, _>>()
        .map_err(|_| failed("not a PEM file of certificates".to_owned()))?;
    if certificates.is_empty() {
        return Err(failed("holds no PEM certificate".to_owned()));
    }
    let mut roots = RootCertStore::empty();
    for certificate in &certificates {
        (roots.add(certificate.clone())).map_err(|error| failed(error.to_string()))?;
    }
    Ok(certificates.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_transport_is_one_of_three_words() {
        assert_eq!(transport(None).ok(), Some(Transport::Auto));
        // The chart always sets the variable, so `auto` arrives as the word.
        assert_eq!(transport(Some("auto")).ok(), Some(Transport::Auto));
        assert_eq!(transport(Some("grpc")).ok(), Some(Transport::Grpc));
        assert_eq!(transport(Some("long-poll")).ok(), Some(Transport::LongPoll));
        assert!(transport(Some("long_poll")).is_err(), "the API's word");
    }

    #[test]
    fn a_proxy_url_gives_its_tunnel_and_basic_credentials_and_hides_them() -> Result<(), Error> {
        let plain = proxy("http://proxy.corp.example:3128")?;
        assert_eq!(plain.authority, "proxy.corp.example:3128");
        assert!(plain.authorization.is_none());
        assert_eq!(
            proxy("http://proxy.corp.example")?.authority,
            "proxy.corp.example:80"
        );
        let with = proxy("http://scanner:s3cr%3At@[::1]:3128/")?;
        assert_eq!(with.authority, "[::1]:3128");
        let header = with
            .authorization
            .clone()
            .ok_or(Error::SecretSetting { name: "", rule: "" })?;
        assert_eq!(header.to_str().ok(), Some("Basic c2Nhbm5lcjpzM2NyOnQ="));
        assert!(!format!("{with:?}").contains("Basic"));
        // One fault in each URL, so each rule is the only one that can refuse it.
        for (refused, rule) in [
            ("https://u:s3cr3t@proxy:3128", "an http:// URL"),
            ("socks5://u:s3cr3t@proxy:1080", "an http:// URL"),
            ("http://u:s3cr3t@proxy:3128/path", "without a path or query"),
            ("http://proxy:3128?s3cr3t", "without a path or query"),
            ("http://u:s3cr3t@proxy:3128#f", "without a path or query"),
            ("http://%ff:s3cr3t@proxy:3128", "user info in UTF-8"),
            ("proxy?s3cr3t", "a URL like"),
        ] {
            let error = proxy(refused).err().map(|error| error.to_string());
            assert!(
                error.as_deref().is_some_and(|text| text.contains(PROXY_URL)
                    && text.contains(rule)
                    && !text.contains("s3cr3t")),
                "{refused}: {error:?}"
            );
        }
        Ok(())
    }
}

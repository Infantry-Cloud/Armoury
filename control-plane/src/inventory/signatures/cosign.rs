//! One `cosign verify` call: its run folder (Docker config, trusted root, key), argv and whole
//! environment. Credentials go only in the folder's Docker config; argv names the digest, never a
//! tag; every host but the registry goes through the call's own proxy guard (`guard.rs`).

use std::{io::Write, os::unix::fs::OpenOptionsExt, path::Path};

use base64::{Engine, engine::general_purpose::STANDARD};
use oci_client::secrets::RegistryAuth;
use serde_json::json;

use super::signer::Signer;
use crate::{inventory::registry::PullAccess, tools};

pub const RUN_FOLDER: &str = "armoury-cosign-";

/// What one call needs: the registry access, the reference, the trusted root's text and the URL
/// of the proxy guard.
pub struct Target<'a> {
    pub access: &'a PullAccess,
    pub repository: &'a str,
    pub digest: &'a str,
    pub trusted_root: &'a str,
    pub proxy: &'a str,
}

/// cosign's argv and its whole environment.
pub type Call = (Vec<String>, Vec<(String, String)>);

/// Writes the call's files into `folder` and gives its argv and environment.
pub fn prepare(target: &Target<'_>, signer: &Signer, folder: &Path) -> Result<Call, tools::Error> {
    let root = folder.join("trusted_root.json");
    private_file(&root, target.trusted_root.as_bytes())?;
    private_file(
        &folder.join("config.json"),
        docker_config(target.access).as_bytes(),
    )?;
    let mut args = vec![
        "verify".to_owned(),
        "--trusted-root".to_owned(),
        root.display().to_string(),
    ];
    if target.access.http {
        args.push("--allow-http-registry".to_owned());
    }
    match signer {
        Signer::Key { public_key, .. } => {
            let key = folder.join("signer.pub");
            private_file(&key, public_key.as_bytes())?;
            // Key signers are checked without the transparency log (O9).
            args.extend([
                "--key".to_owned(),
                key.display().to_string(),
                "--insecure-ignore-tlog".to_owned(),
            ]);
        }
        Signer::Keyless { issuer, subject } => args.extend([
            "--certificate-identity".to_owned(),
            subject.clone(),
            "--certificate-oidc-issuer".to_owned(),
            issuer.clone(),
        ]),
    }
    args.push(format!(
        "{}/{}@{}",
        target.access.authority, target.repository, target.digest
    ));
    let own = folder.display().to_string();
    let env = [
        ("HOME", own.clone()),
        ("TMPDIR", own.clone()),
        ("DOCKER_CONFIG", own),
        ("HTTPS_PROXY", target.proxy.to_owned()),
        ("HTTP_PROXY", target.proxy.to_owned()),
        ("NO_PROXY", target.access.authority.clone()),
    ]
    .map(|(name, value)| (name.to_owned(), value))
    .to_vec();
    Ok((args, env))
}

/// The Docker `config.json` with this registry's credentials only: Basic as `auth`, a provider
/// token as `registrytoken`; no entry for an anonymous registry.
pub fn docker_config(access: &PullAccess) -> String {
    let entry = match &access.auth {
        RegistryAuth::Basic(user, password) => {
            Some(json!({ "auth": STANDARD.encode(format!("{user}:{password}")) }))
        }
        RegistryAuth::Bearer(token) => Some(json!({ "registrytoken": token })),
        RegistryAuth::Anonymous => None,
    };
    let mut auths = serde_json::Map::new();
    if let Some(entry) = entry {
        auths.insert(access.authority.clone(), entry);
    }
    json!({ "auths": auths }).to_string()
}

/// A file only the control plane's user can read; the folder is 0700 too.
fn private_file(path: &Path, bytes: &[u8]) -> Result<(), tools::Error> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(tools::Error::Io)?;
    file.write_all(bytes).map_err(tools::Error::Io)
}

#[cfg(test)]
mod tests {
    use oci_client::secrets::RegistryAuth;

    use super::*;
    use crate::inventory::{registry::Registry, signatures::BUILT_IN_ROOT};

    const DIGEST: &str = "sha256:c65807f0db417acb213e4e982c1be730f93a58f34a06ff5115c81b0fc0fa8ddf";
    const ISSUER: &str = "https://token.actions.githubusercontent.com";
    const SUBJECT: &str = "https://github.com/acme/app/.github/workflows/release.yml@refs/tags/v1";

    #[test]
    fn a_call_has_credentials_only_in_its_docker_config() -> Result<(), tools::Error> {
        let folder = tools::RunFolder::create(&std::env::temp_dir(), "armoury-cosign-test-")?;
        let password = "p4ss-".to_owned() + &uuid::Uuid::now_v7().simple().to_string();
        let access = PullAccess {
            authority: "registry.example:5000".to_owned(),
            http: true,
            auth: RegistryAuth::Basic("reader".to_owned(), password.clone()),
        };
        let target = Target {
            access: &access,
            repository: "team/app",
            digest: DIGEST,
            trusted_root: BUILT_IN_ROOT,
            proxy: "http://127.0.0.1:41234",
        };
        let keyless = Signer::Keyless {
            issuer: ISSUER.to_owned(),
            subject: SUBJECT.to_owned(),
        };
        let (args, env) = prepare(&target, &keyless, folder.path())?;
        assert_eq!(args.first().map(String::as_str), Some("verify"));
        assert_eq!(
            args.last(),
            Some(&format!("registry.example:5000/team/app@{DIGEST}"))
        );
        for flag in [
            "--trusted-root",
            "--allow-http-registry",
            "--certificate-identity",
            "--certificate-oidc-issuer",
        ] {
            assert!(args.iter().any(|arg| arg == flag), "{flag}: {args:?}");
        }
        assert!(
            !args
                .iter()
                .any(|arg| arg.contains(&password) || arg.contains("regexp"))
        );
        let names: Vec<&str> = env.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            [
                "HOME",
                "TMPDIR",
                "DOCKER_CONFIG",
                "HTTPS_PROXY",
                "HTTP_PROXY",
                "NO_PROXY"
            ]
        );
        assert!(!env.iter().any(|(_, value)| value.contains(&password)));
        let variable = |name| {
            env.iter()
                .find(|(each, _)| each == name)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(variable("HTTPS_PROXY"), Some("http://127.0.0.1:41234"));
        assert_eq!(variable("NO_PROXY"), Some("registry.example:5000"));
        let config =
            std::fs::read_to_string(folder.path().join("config.json")).map_err(tools::Error::Io)?;
        let config: serde_json::Value = serde_json::from_str(&config).expect("a Docker config");
        let basic = base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            format!("reader:{password}"),
        );
        assert_eq!(
            config["auths"]["registry.example:5000"]["auth"],
            basic.as_str()
        );
        let token = PullAccess {
            auth: RegistryAuth::Bearer("t0ken".to_owned()),
            ..access
        };
        let config: serde_json::Value = serde_json::from_str(&docker_config(&token)).expect("JSON");
        assert_eq!(
            config["auths"]["registry.example:5000"]["registrytoken"],
            "t0ken"
        );
        Ok(())
    }

    /// The arguments of one call that contain `word`, for a registry saved as `url`.
    fn arguments_with(url: &str, signer: &Signer, word: &str) -> Vec<String> {
        let base = reqwest::Url::parse(url).expect("a registry URL");
        let registry = Registry::new(base, RegistryAuth::Anonymous, reqwest::Client::new())
            .expect("a registry session");
        let access = registry.pull_access();
        let target = Target {
            access: &access,
            repository: "team/app",
            digest: DIGEST,
            trusted_root: BUILT_IN_ROOT,
            proxy: "http://127.0.0.1:41234",
        };
        let folder = tools::RunFolder::create(&std::env::temp_dir(), "armoury-cosign-test-")
            .expect("a run folder");
        let (args, _) = prepare(&target, signer, folder.path()).expect("a call");
        args.into_iter().filter(|arg| arg.contains(word)).collect()
    }

    fn signers() -> [Signer; 2] {
        let key = Signer::Key {
            public_key: "-----BEGIN PUBLIC KEY-----\n".to_owned(),
            fingerprint: "sha256:00".to_owned(),
        };
        let keyless = Signer::Keyless {
            issuer: ISSUER.to_owned(),
            subject: SUBJECT.to_owned(),
        };
        [key, keyless]
    }

    #[test]
    fn only_a_key_signer_skips_the_transparency_log() {
        let [key, keyless] = signers();
        // O9: a key signature needs no log entry; a keyless one is checked against the log.
        let insecure = |signer| arguments_with("https://registry.example", signer, "insecure");
        assert_eq!(insecure(&key), ["--insecure-ignore-tlog"]);
        assert_eq!(insecure(&keyless), Vec::<String>::new());
    }

    #[test]
    fn only_an_http_registry_allows_plain_http() {
        // With the flag, cosign falls back from HTTPS to HTTP and can send the credentials in clear.
        let allowed = ["--allow-http-registry".to_owned()];
        let urls: [(&str, &[String]); 4] = [
            ("https://registry.example", &[]),
            ("https://registry.example:5000", &[]),
            ("http://registry.example", &allowed),
            ("http://registry.example:5000", &allowed),
        ];
        for signer in &signers() {
            for (url, flags) in urls {
                let arguments = arguments_with(url, signer, "allow-http");
                assert_eq!(arguments, flags, "{url} {}", signer.label());
            }
        }
    }
}

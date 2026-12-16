//! Story 4.11 signing keys: a key as the chart generates it and an operator's cosign key, each in
//! the folder that the control plane mounts, and a cosign that the tests can watch and stop.

use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};

use super::super::{
    TestResult,
    bundle::{KeyPair, Workspace, cosign},
    sbom::real_binary,
    secret,
};

/// The folder of the mounted signing Secret (chart: `/etc/armoury/signing`).
pub const KEY_DIR: &str = "ARMOURY_SIGNING_KEY_DIR";
/// The PEM public keys of earlier signing keys (chart: `control-plane.signing.previousPublicKeys`).
pub const PREVIOUS_KEYS: &str = "ARMOURY_SIGNING_PREVIOUS_PUBLIC_KEYS";
pub const COSIGN: &str = "ARMOURY_TEST_COSIGN";
/// What the wrapped cosign writes to stderr when it refuses to sign.
pub const REFUSAL: &str = "signing refused by the test";
/// The key that the chart generates in `<release>-signing-key`.
pub const CHART_KEY_FILE: &str = "signing-key.pem";

/// Settings of `serve` and of `armoury ledger`: `None` removes the variable.
pub type Env = Vec<(&'static str, Option<String>)>;

/// A signing key in the folder that the control plane reads, and what the tests know about it.
pub struct SigningKey {
    pub dir: PathBuf,
    /// The PEM public key that cosign derived; the control plane never wrote it.
    pub public: PathBuf,
    /// Text that must stay in the folder: the lines of the private key, and its password if any.
    pub secrets: Vec<String>,
}

impl SigningKey {
    /// A P-256 key as the chart generates it: the folder `name` holds `signing-key.pem` only.
    pub fn generated(work: &Workspace, name: &str) -> TestResult<Self> {
        let dir = work.folder(name)?;
        let pem = chart_key(&work.folder(&format!("{name}-chart"))?)?;
        let key = dir.join(CHART_KEY_FILE);
        std::fs::write(&key, &pem)?;
        // cosign derives the public key in another folder, so the mounted folder keeps one file.
        let derived = work.folder(&format!("{name}-public"))?;
        let output = Command::new(cosign()?)
            .env_clear()
            .env("HOME", &derived)
            .env("COSIGN_PASSWORD", secret())
            .current_dir(&derived)
            .args(["import-key-pair", "--output-key-prefix", "derived", "--key"])
            .arg(&key)
            .stdin(Stdio::null())
            .output()?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("cosign import-key-pair: {stderr}").into());
        }
        let public = derived.join("derived.pub");
        // NOTE: SEC 1 carries the public point too; a key line made only of its bytes is public.
        let public_text = body_lines(&std::fs::read_to_string(&public)?).concat();
        let mut secrets = body_lines(&pem);
        secrets.retain(|line| !public_text.contains(line.as_str()));
        Ok(Self {
            dir,
            public,
            secrets,
        })
    }

    /// An operator key in the layout of cosign's `k8s://` Secret: `cosign.key`, `cosign.pub` and
    /// `cosign.password` in the folder `name`.
    pub fn operator(work: &Workspace, name: &str) -> TestResult<Self> {
        let dir = work.folder(name)?;
        let pair = KeyPair::generate(&dir, "cosign", &secret())?;
        std::fs::write(dir.join("cosign.password"), &pair.password)?;
        let mut secrets = body_lines(&std::fs::read_to_string(&pair.private)?);
        secrets.push(pair.password);
        Ok(Self {
            dir,
            public: pair.public,
            secrets,
        })
    }

    pub fn public_pem(&self) -> TestResult<String> {
        Ok(std::fs::read_to_string(&self.public)?)
    }

    /// `sha256:<hex>` of the public key's DER, as the statement and the key entry name the key.
    pub fn fingerprint(&self) -> TestResult<String> {
        let der = der_of(&self.public_pem()?)?;
        Ok(format!("sha256:{}", hex::encode(Sha256::digest(der))))
    }

    /// The settings of a control plane that signs with this key, runs the real cosign and still
    /// trusts the public keys of `previous`.
    pub fn env(&self, previous: &[&SigningKey]) -> TestResult<Env> {
        let mut trusted = String::new();
        for key in previous {
            trusted.push_str(&key.public_pem()?);
        }
        Ok(vec![
            (KEY_DIR, Some(self.dir.display().to_string())),
            (COSIGN, Some(cosign()?.display().to_string())),
            (PREVIOUS_KEYS, (!trusted.is_empty()).then_some(trusted)),
        ])
    }
}

/// The signing settings that every served control plane gets unless its test sets its own: one
/// operator key for all test processes, made once in the temporary folder (no key in the repository).
pub fn harness_env() -> Vec<(&'static str, String)> {
    let made = || -> TestResult<Vec<(&'static str, String)>> {
        let dir = std::env::temp_dir().join("armoury-test-signing-key");
        if !dir.join("cosign.password").is_file() {
            // A whole folder moved into place, so a parallel test never reads half a key.
            let draft = std::env::temp_dir().join(format!("armoury-test-signing-key-{}", secret()));
            std::fs::create_dir_all(&draft)?;
            let pair = KeyPair::generate(&draft, "cosign", &secret())?;
            std::fs::write(draft.join("cosign.password"), &pair.password)?;
            if std::fs::rename(&draft, &dir).is_err() {
                std::fs::remove_dir_all(&draft)?;
            }
        }
        Ok(vec![
            (KEY_DIR, dir.display().to_string()),
            (COSIGN, cosign()?.display().to_string()),
        ])
    };
    made().unwrap_or_else(|error| panic!("the harness signing key: {error}"))
}

/// The DER of a PEM block.
pub fn der_of(pem: &str) -> TestResult<Vec<u8>> {
    Ok(STANDARD.decode(body_lines(pem).concat())?)
}

/// The base64 lines of a PEM block.
fn body_lines(pem: &str) -> Vec<String> {
    pem.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("-----"))
        .map(str::to_owned)
        .collect()
}

/// A key from Helm's `genPrivateKey "ecdsa"`, the function of the chart's Secret template; the
/// repository holds no private key.
fn chart_key(chart: &Path) -> TestResult<String> {
    std::fs::create_dir_all(chart.join("templates"))?;
    std::fs::write(
        chart.join("Chart.yaml"),
        "apiVersion: v2\nname: key\nversion: 0.0.0\n",
    )?;
    std::fs::write(
        chart.join("templates/key.yaml"),
        "apiVersion: v1\nkind: Secret\nmetadata:\n  name: key\nstringData:\n  \
         signing-key.pem: {{ genPrivateKey \"ecdsa\" | quote }}\n",
    )?;
    let output = Command::new(real_binary("helm")?)
        .env_clear()
        .env("HOME", chart)
        .args(["template", "key"])
        .arg(chart)
        .stdin(Stdio::null())
        .output()?;
    let rendered = String::from_utf8_lossy(&output.stdout);
    let quoted = rendered
        .lines()
        .find_map(|line| line.trim().strip_prefix("signing-key.pem: "))
        .ok_or_else(|| {
            let stderr = String::from_utf8_lossy(&output.stderr);
            format!("helm template rendered no key: {stderr}")
        })?;
    // `quote` writes a Go string, which is a JSON string for PEM text.
    Ok(serde_json::from_str(quoted)?)
}

/// True when the real cosign verifies `signature` over `statement` with the PEM key `public`,
/// offline; a test that expects false also shows a true case with the same bytes.
pub fn verifies(public: &Path, statement: &[u8], signature: &[u8]) -> TestResult<bool> {
    let work = Workspace::create("verify")?;
    let (blob, bundle) = (work.path.join("statement"), work.path.join("signature"));
    std::fs::write(&blob, statement)?;
    std::fs::write(&bundle, signature)?;
    let status = Command::new(cosign()?)
        .env_clear()
        .env("HOME", &work.path)
        .current_dir(&work.path)
        .args(["verify-blob", "--insecure-ignore-tlog=true", "--key"])
        .arg(public)
        .arg("--bundle")
        .args([&bundle, &blob])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    Ok(status.success())
}

/// A Sigstore bundle of `statement` from the real cosign and the operator key `key`, without the
/// spaces that some cosign builds add: the form that the control plane stores.
pub fn signed(key: &SigningKey, statement: &[u8]) -> TestResult<String> {
    let work = Workspace::create("sign")?;
    let (blob, bundle) = (work.path.join("statement"), work.path.join("signature"));
    std::fs::write(&blob, statement)?;
    let password = std::fs::read_to_string(key.dir.join("cosign.password"))?;
    let output = Command::new(cosign()?)
        .env_clear()
        .env("HOME", &work.path)
        .env("COSIGN_PASSWORD", password)
        .current_dir(&work.path)
        .args([
            "sign-blob",
            "--use-signing-config=false",
            "--tlog-upload=false",
            "--key",
        ])
        .arg(key.dir.join("cosign.key"))
        .arg("--bundle")
        .args([&bundle, &blob])
        .stdin(Stdio::null())
        .output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("cosign sign-blob: {stderr}").into());
    }
    Ok(std::fs::read_to_string(&bundle)?.replace([' ', '\n'], ""))
}

/// A cosign that writes down each call and its key password, then runs the real one; it refuses
/// `sign-blob` while `refuse_signing(true)` holds and `verify-blob` while `refuse_verifying(true)`
/// holds.
pub struct WrappedCosign {
    pub path: PathBuf,
    seen: PathBuf,
}

impl WrappedCosign {
    pub fn create(work: &Workspace) -> TestResult<Self> {
        let seen = work.folder("cosign-seen")?;
        let path = seen.join("cosign");
        // Shell built-ins only: cosign runs with a cleared environment and no `PATH`.
        let script = format!(
            "#!/bin/sh\necho \"$*\" >> '{seen}/arguments'\necho \"$COSIGN_PASSWORD\" >> '{seen}/passwords'\n\
             if [ \"$1\" = sign-blob ] && [ -e '{seen}/refuse' ]; then echo 'Error: {REFUSAL}' >&2; exit 1; fi\n\
             if [ \"$1\" = verify-blob ] && [ -e '{seen}/refuse-verify' ]; then echo 'Error: none verified' >&2; exit 1; fi\n\
             exec '{real}' \"$@\"\n",
            seen = seen.display(),
            real = cosign()?.display()
        );
        std::fs::write(&path, script)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        Ok(Self { path, seen })
    }

    /// `sign-blob` exits 1 with `REFUSAL`; `verify-blob` still verifies.
    pub fn refuse_signing(&self, refuse: bool) -> TestResult {
        self.flag("refuse", refuse)
    }

    /// `verify-blob` exits 1 as for a signature that does not verify; `sign-blob` still signs.
    pub fn refuse_verifying(&self, refuse: bool) -> TestResult {
        self.flag("refuse-verify", refuse)
    }

    fn flag(&self, name: &str, refuse: bool) -> TestResult {
        let flag = self.seen.join(name);
        if refuse {
            std::fs::write(flag, "")?;
        } else if flag.exists() {
            std::fs::remove_file(flag)?;
        }
        Ok(())
    }

    /// One line for each call: the arguments.
    pub fn arguments(&self) -> TestResult<String> {
        Ok(std::fs::read_to_string(self.seen.join("arguments"))?)
    }

    /// Every key password that a call got in `COSIGN_PASSWORD`.
    pub fn passwords(&self) -> TestResult<Vec<String>> {
        let mut passwords: Vec<String> = std::fs::read_to_string(self.seen.join("passwords"))?
            .lines()
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect();
        passwords.sort();
        passwords.dedup();
        Ok(passwords)
    }
}

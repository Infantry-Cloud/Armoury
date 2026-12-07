//! Unit tests of Syft's platform choice, steady failure reasons and the package values stored.

use std::path::Path;

use serde_json::json;

use super::*;

fn manifest(value: serde_json::Value) -> OciManifest {
    serde_json::from_value(value).unwrap()
}

fn index(platforms: &[serde_json::Value]) -> OciManifest {
    let children: Vec<_> = platforms
        .iter()
        .enumerate()
        .map(|(at, platform)| {
            json!({
                "mediaType": "application/vnd.oci.image.manifest.v1+json",
                "digest": format!("sha256:{}", at.to_string().repeat(64)),
                "size": 1,
                "platform": platform,
            })
        })
        .collect();
    manifest(json!({
        "schemaVersion": 2,
        "mediaType": "application/vnd.oci.image.index.v1+json",
        "manifests": children,
    }))
}

#[test]
fn the_platform_is_amd64_when_the_index_has_it_else_its_first_child() {
    let arm = json!({ "os": "linux", "architecture": "arm64", "variant": "v8" });
    let amd = json!({ "os": "linux", "architecture": "amd64" });
    let arm7 = json!({ "os": "linux", "architecture": "arm", "variant": "v7" });
    assert_eq!(
        platform(&index(&[arm.clone(), amd])).as_deref(),
        Some("linux/amd64")
    );
    assert_eq!(
        platform(&index(&[arm.clone(), arm7.clone()])).as_deref(),
        Some("linux/arm64/v8"),
        "an index without linux/amd64 takes its first child"
    );
    assert_eq!(
        platform(&index(&[
            json!({ "os": "linux", "architecture": "s390x" }),
            arm
        ]))
        .as_deref(),
        Some("linux/s390x")
    );
    let single = manifest(json!({
        "schemaVersion": 2,
        "mediaType": "application/vnd.oci.image.manifest.v1+json",
        "config": { "mediaType": "application/vnd.oci.image.config.v1+json", "digest": format!("sha256:{}", "a".repeat(64)), "size": 2 },
        "layers": [],
    }));
    assert_eq!(platform(&single), None, "a single image gets no --platform");
}

#[test]
fn a_reason_is_the_same_on_every_attempt() {
    let first = Path::new("/tmp/armoury-syft-0001");
    let second = Path::new("/tmp/armoury-syft-0002");
    let stderr = |workdir: &Path, seconds: &str| tools::Error::Exit {
        code: Some(1),
        stderr: format!(
            "[{seconds}]  INFO pulling\n[{seconds}] ERROR could not write {}/layer: no space\n[x] kept\n",
            workdir.display()
        ),
    };
    let shown = |error: tools::Error| match error {
        tools::Error::Exit { stderr, .. } => stderr,
        other => panic!("not an exit error: {other}"),
    };
    let one = shown(redact(stderr(first, "0001"), &[], first));
    let two = shown(redact(stderr(second, "0042"), &[], second));
    assert_eq!(one, two);
    assert_eq!(
        one,
        " INFO pulling\nERROR could not write <run folder>/layer: no space\n[x] kept\n"
    );
}

#[test]
fn package_values_fit_the_database_and_its_indexes() {
    let long = "p".repeat(INDEXED_LIMIT + 1);
    let document = json!({
        "descriptor": { "version": "1.57.2" },
        "artifacts": [
            { "name": "nul\u{0}name", "version": "1\u{0}.0", "type": "a\u{0}pk", "purl": "pkg:apk/x\u{0}@1" },
            { "name": "long-purl", "version": "1", "type": "apk", "purl": format!("pkg:apk/{long}") },
            { "name": long, "version": "1", "type": "apk" },
            { "name": "\u{0}", "version": "1", "type": "apk" },
            { "name": "plain", "version": "2", "type": "apk", "purl": "pkg:apk/plain@2" }
        ]
    });
    let generated = parse(serde_json::to_vec(&document).unwrap()).unwrap();
    let stored: Vec<(&str, &str, &str, Option<&str>)> = generated
        .packages
        .iter()
        .map(|package| {
            (
                package.name.as_str(),
                package.version.as_str(),
                package.package_type.as_str(),
                package.purl.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        stored,
        [
            ("nulname", "1.0", "apk", Some("pkg:apk/x@1")),
            ("long-purl", "1", "apk", None),
            ("plain", "2", "apk", Some("pkg:apk/plain@2")),
        ],
        "NUL removed, an over-long purl dropped, an over-long or empty name skipped"
    );
}

#[test]
fn a_model_is_pulled_from_oci_model_with_the_image_credentials() {
    let model = "application/vnd.docker.ai.model.config.v0.1+json";
    assert_eq!(artifact_source(model), Some("oci-model"));
    for uncatalogued in [
        "application/vnd.cncf.helm.config.v1+json",
        "application/vnd.dev.cosign.simplesigning.v1+json",
        "application/vnd.oci.image.config.v1+json",
    ] {
        assert_eq!(artifact_source(uncatalogued), None, "{uncatalogued}");
    }
    let digest = format!("sha256:{}", "a".repeat(64));
    let token = format!("token-{}", "t".repeat(8));
    let access = PullAccess {
        authority: "127.0.0.1:5000".to_owned(),
        http: true,
        auth: RegistryAuth::Bearer(token.clone()),
    };
    let workdir = Path::new("/tmp/armoury-syft-run");
    let model_call = syft_call(
        &access,
        "ai/tiny",
        &digest,
        None,
        Some("oci-model"),
        workdir,
    );
    let (args, env) = model_call;
    assert_eq!(
        args,
        [
            format!("127.0.0.1:5000/ai/tiny@{digest}").as_str(),
            "--from",
            "oci-model",
            "-o",
            "syft-json"
        ]
    );
    let (_, image_env) = syft_call(&access, "ai/tiny", &digest, None, None, workdir);
    assert_eq!(env, image_env, "the same environment as an image");
    assert!(env.contains(&("SYFT_REGISTRY_AUTH_TOKEN".to_owned(), token)));
}

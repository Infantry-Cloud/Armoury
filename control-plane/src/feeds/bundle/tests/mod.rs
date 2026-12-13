//! The bundle commands' arguments and the `.partial` guard of `create`; `manifest` and `scope` have
//! the rules of each document with their caps, `tar` the bytes of the tar file.

mod manifest;
mod scope;
mod tar;

use serde_json::Value;

use super::{
    Command, Create, Error,
    create::{publish, write_tar},
    manifest::{MANIFEST, SIGNATURE},
    parse,
};
use crate::tools::RunFolder;

/// What a case is, and how it changes a valid document.
type Change<'a> = (&'a str, &'a dyn Fn(&mut Value));

fn args(text: &str) -> Vec<String> {
    text.split(' ').map(str::to_owned).collect()
}

#[test]
fn each_command_takes_its_own_arguments() {
    assert_eq!(
        parse(&args("create --key k.key --out b.tar")).unwrap(),
        Command::Create(Create {
            key: "k.key".to_owned(),
            scope: None,
            out: Some("b.tar".into()),
        })
    );
    assert_eq!(
        parse(&args("verify --key k.pub b.tar")).unwrap(),
        Command::Verify {
            key: "k.pub".into(),
            bundle: "b.tar".into()
        }
    );
    assert_eq!(parse(&args("scope")).unwrap(), Command::Scope { out: None });
    for refused in [
        "create --scope s.json",
        "create --key a --key b",
        "create --key a extra",
        "verify --key k.pub",
        "verify b.tar",
        "scope --key k",
        "scope --out",
        "import b.tar",
    ] {
        assert!(
            matches!(parse(&args(refused)), Err(Error::Usage(_))),
            "{refused}"
        );
    }
    assert!(matches!(parse(&[]), Err(Error::Usage(_))));
}

#[tokio::test]
async fn a_failed_tar_write_leaves_neither_the_bundle_nor_its_partial_file() {
    let folder = RunFolder::create(&std::env::temp_dir(), "armoury-bundle-test-").unwrap();
    let root = folder.path().join("staging");
    std::fs::create_dir(&root).unwrap();
    for name in [MANIFEST, SIGNATURE] {
        std::fs::write(root.join(name), b"{}").unwrap();
    }
    let out = folder.path().join("fleet.tar");
    let partial = folder.path().join("fleet.tar.partial");
    // A listed file that the staging folder does not hold: the write fails after it began.
    let (seen, staged) = (partial.clone(), root.clone());
    let refused = publish(&out, move |into| {
        assert_eq!(into, seen, "the tar goes to <out>.partial");
        let written = write_tar(into, &staged, &["components/kev/kev.json".to_owned()], 0);
        assert!(into.exists(), "the write began");
        written
    })
    .await
    .unwrap_err();
    assert!(
        refused.starts_with("writing the bundle failed"),
        "{refused}"
    );
    assert!(!out.exists() && !partial.exists());

    // The control: a write that completes becomes the bundle, and no `.partial` stays.
    let size = publish(&out, move |into| write_tar(into, &root, &[], 0))
        .await
        .unwrap();
    assert_eq!(std::fs::metadata(&out).unwrap().len(), size);
    assert!(!partial.exists());
}

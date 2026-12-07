//! Cargo tests: crate names, index paths, `dl` markers and index lines.

use super::*;

const CKSUM: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

fn line(name: &str, vers: &str) -> Line {
    Line {
        name: name.to_owned(),
        vers: vers.to_owned(),
        cksum: CKSUM.to_owned(),
    }
}

#[test]
fn crate_names_follow_cargo_rules() {
    for good in ["time", "serde_json", "a", "Inflector", "x-1"] {
        assert!(entry(good), "{good}");
    }
    for bad in ["", "1abc", "-a", "a.b", "a/b", "a b"] {
        assert!(!entry(bad), "{bad}");
    }
    assert!(!entry(&"a".repeat(NAME_LIMIT + 1)));
}

#[test]
fn index_paths_follow_the_name_length() {
    assert_eq!(index_path("a"), "1/a");
    assert_eq!(index_path("ab"), "2/ab");
    assert_eq!(index_path("abc"), "3/a/abc");
    assert_eq!(index_path("time"), "ti/me/time");
    assert_eq!(index_path("Inflector"), "in/fl/inflector");
}

#[test]
fn dl_fills_its_markers_or_gets_the_default_path() {
    assert_eq!(
        download("https://static.crates.io/crates", &line("time", "0.1.43")),
        "https://static.crates.io/crates/time/0.1.43/download"
    );
    assert_eq!(
        download(
            "https://dl.example/{prefix}/{lowerprefix}/{crate}/{crate}-{version}.crate?sum={sha256-checksum}",
            &line("Inflector", "0.11.4")
        ),
        format!("https://dl.example/In/fl/in/fl/Inflector/Inflector-0.11.4.crate?sum={CKSUM}")
    );
}

#[test]
fn index_lines_are_versions_of_the_crate_yanked_kept() {
    let body = format!(
        "{{\"name\":\"time\",\"vers\":\"0.1.43\",\"cksum\":\"{CKSUM}\",\"yanked\":true,\"deps\":[]}}\n\n\
         {{\"name\":\"time\",\"vers\":\"0.1.44\",\"cksum\":\"{CKSUM}\",\"yanked\":false}}\n"
    );
    let found = lines(&body, "time").unwrap();
    assert_eq!(found, [line("time", "0.1.43"), line("time", "0.1.44")]);
    // The filter entry is stored lower case; the index keeps the published case.
    let body = format!("{{\"name\":\"Inflector\",\"vers\":\"0.11.4\",\"cksum\":\"{CKSUM}\"}}\n");
    assert_eq!(
        lines(&body, "inflector").unwrap(),
        [line("Inflector", "0.11.4")]
    );
    for bad in [
        "not json".to_owned(),
        format!("{{\"name\":\"other\",\"vers\":\"1.0.0\",\"cksum\":\"{CKSUM}\"}}"),
        "{\"name\":\"time\",\"vers\":\"1.0.0\",\"cksum\":\"00\"}".to_owned(),
        format!("{{\"name\":\"time\",\"vers\":\"../1\",\"cksum\":\"{CKSUM}\"}}"),
    ] {
        let failure = lines(&bad, "time").unwrap_err();
        assert_eq!(failure.code, FailureCode::InvalidResponse, "{bad}");
    }
}

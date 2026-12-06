//! PyPI parsing tests: names, both page formats, versions from file names and the file choice.

use super::*;

const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn page() -> Url {
    Url::parse("https://mirror.example/simple/six/").unwrap()
}

fn file(filename: &str, sha256: Option<&str>) -> File {
    File {
        filename: filename.to_owned(),
        url: page().join(filename).unwrap(),
        sha256: sha256.map(str::to_owned),
    }
}

#[test]
fn names_follow_pep_508_and_normalise() {
    for good in ["six", "Django", "python-dateutil", "zope.interface", "a_b"] {
        assert!(entry(good), "{good}");
    }
    for bad in ["", "-six", "six-", "six/", "a b", "@team/"] {
        assert!(!entry(bad), "{bad}");
    }
    assert_eq!(normalise("Zope.Interface__x"), "zope-interface-x");
}

#[test]
fn both_page_formats_give_their_files() {
    let json = format!(
        r#"{{"meta": {{"api-version": "1.0"}}, "name": "six", "files": [
            {{"filename": "six-1.0.tar.gz", "url": "../../files/six-1.0.tar.gz", "hashes": {{"sha256": "{SHA}"}}}},
            {{"filename": "six-1.0-py3-none-any.whl", "url": "https://files.example/six-1.0-py3-none-any.whl", "hashes": {{}}}}
        ]}}"#
    );
    let parsed = files(&json, "application/vnd.pypi.simple.v1+json", &page()).unwrap();
    assert_eq!(
        parsed[0].url.as_str(),
        "https://mirror.example/files/six-1.0.tar.gz"
    );
    assert_eq!(parsed[0].sha256.as_deref(), Some(SHA));
    assert_eq!(parsed[1].sha256, None);

    let html = format!(
        r#"<!DOCTYPE html><html><body>
        <a href="../../files/six-1.0.tar.gz#sha256={SHA}" data-requires-python="&gt;=3">six-1.0.tar.gz</a><br/>
        <a href="https://files.example/six-1.0-py3-none-any.whl?a=1&amp;b=2">six-1.0-py3-none-any.whl</a>
        </body></html>"#
    );
    let parsed = files(&html, "text/html", &page()).unwrap();
    assert_eq!(
        parsed[0],
        File {
            filename: "six-1.0.tar.gz".to_owned(),
            url: Url::parse("https://mirror.example/files/six-1.0.tar.gz").unwrap(),
            sha256: Some(SHA.to_owned()),
        }
    );
    assert_eq!(
        parsed[1].url.as_str(),
        "https://files.example/six-1.0-py3-none-any.whl?a=1&b=2"
    );
    assert_eq!(parsed[1].filename, "six-1.0-py3-none-any.whl");
}

#[test]
fn a_file_name_gives_its_version() {
    let cases = [
        (
            "requests-2.32.3-py3-none-any.whl",
            "requests",
            Some(("2.32.3", Format::Zip)),
        ),
        (
            "requests-2.32.3.tar.gz",
            "requests",
            Some(("2.32.3", Format::TarGz)),
        ),
        (
            "python-dateutil-2.8.2.tar.gz",
            "python-dateutil",
            Some(("2.8.2", Format::TarGz)),
        ),
        (
            "python_dateutil-2.8.2-py2.py3-none-any.whl",
            "python-dateutil",
            Some(("2.8.2", Format::Zip)),
        ),
        (
            "Zope.Interface-5.0.zip",
            "zope-interface",
            Some(("5.0", Format::Zip)),
        ),
        ("requests-2.0.egg", "requests", None),
        ("other-1.0.tar.gz", "requests", None),
    ];
    for (filename, project, expected) in cases {
        let found = version(filename, project);
        let expected = expected.map(|(version, format)| (version.to_owned(), format));
        assert_eq!(found, expected, "{filename}");
    }
}

#[test]
fn a_version_takes_its_first_wheel_else_its_first_sdist() {
    let files = [
        file("six-1.0.tar.gz", Some(SHA)),
        file("six-1.0-py3-none-win32.whl", Some(SHA)),
        file("six-1.0-py3-none-any.whl", Some(SHA)),
        file("six-2.0.zip", Some(SHA)),
        file("six-2.0.tar.gz", Some(SHA)),
        file("six-3.0-py3-none-any.whl", None),
        file("six-3.0.tar.gz", Some(SHA)),
        file("six-4.0.tar.gz", None),
        file("six-5.0.tar.gz", Some("abc")),
        file("six-6.0.tar.gz", Some(&"g".repeat(64))),
    ];
    let chosen: Vec<(String, String)> = choose(&files, "Six")
        .into_iter()
        .map(|(version, file)| (version, file.filename))
        .collect();
    assert_eq!(
        chosen,
        [
            ("1.0".to_owned(), "six-1.0-py3-none-any.whl".to_owned()),
            ("2.0".to_owned(), "six-2.0.tar.gz".to_owned()),
            ("3.0".to_owned(), "six-3.0.tar.gz".to_owned()),
        ],
        "a file without a sha256 of 64 hex characters is never chosen"
    );
}

#[test]
fn only_a_simple_index_page_is_read() {
    let json = r#"{"meta": {"api-version": "1.1"}, "name": "six", "files": []}"#;
    assert_eq!(
        files(
            json,
            "application/vnd.pypi.simple.v1+json; charset=utf-8",
            &page()
        ),
        Ok(Vec::new())
    );
    let html = r#"<a href="six-1.0.tar.gz">six-1.0.tar.gz</a>"#;
    for media in [
        "text/html; charset=utf-8",
        "application/vnd.pypi.simple.v1+html",
    ] {
        assert_eq!(
            files(html, media, &page()).map(|found| found.len()),
            Ok(1),
            "{media}"
        );
    }
    let refused = [
        (
            r#"{"error": "not found"}"#,
            "application/vnd.pypi.simple.v1+json",
        ),
        (
            r#"{"name": "six", "files": []}"#,
            "application/vnd.pypi.simple.v1+json",
        ),
        (
            r#"{"meta": {"api-version": "1.0"}, "files": []}"#,
            "application/json",
        ),
        ("<html>Sign in</html>", "text/plain"),
        ("<html>Sign in</html>", ""),
    ];
    for (body, media) in refused {
        let failure = files(body, media, &page()).expect_err(body);
        assert_eq!(
            failure.code,
            FailureCode::InvalidResponse,
            "{body} as {media:?}"
        );
    }
}

#[test]
fn anchors_take_either_quote_any_case_and_a_quoted_bracket() {
    let html = r#"<A HREF='a-1.0.tar.gz#sha256=AA'>a-1.0.tar.gz</A>
        <a data-requires-python=">=3" href="b-1.0.tar.gz">b-1.0.tar.gz</a>
        <a
          class=x Href=c-1.0.tar.gz>c-1.0.tar.gz</a>
        <abbr title="no anchor">x</abbr><a name="no-href">d</a>"#;
    assert_eq!(
        html::anchors(html),
        [
            (
                "a-1.0.tar.gz#sha256=AA".to_owned(),
                "a-1.0.tar.gz".to_owned()
            ),
            ("b-1.0.tar.gz".to_owned(), "b-1.0.tar.gz".to_owned()),
            ("c-1.0.tar.gz".to_owned(), "c-1.0.tar.gz".to_owned()),
        ]
    );
}

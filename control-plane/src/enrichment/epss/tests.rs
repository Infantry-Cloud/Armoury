//! The EPSS checks: valid scores, each refusal, and a truncated or oversized gzip.

use std::io::Write;

use flate2::{Compression, write::GzEncoder};

use super::*;

const VALID: &str = "#model_version:v2026.06.15,score_date:2026-12-11T12:00:20Z\n\
                     cve,epss,percentile\n\
                     CVE-1999-0001,0.03324,0.8921\n\
                     CVE-2021-44228,0.94358,1.0\n\
                     CVE-2023-21178,0.00054,4e-05\n";

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn valid_scores_keep_the_model_the_date_and_each_raw_value() {
    let scores = parse(&gunzip(&gzip(VALID.as_bytes()), UNPACKED_LIMIT).unwrap()).unwrap();
    assert_eq!(scores.model_version, "v2026.06.15");
    assert_eq!(scores.version(), "2026-12-11");
    assert_eq!(
        scores.rows,
        [
            Row {
                cve_id: "CVE-1999-0001".to_owned(),
                value: "0.03324".to_owned()
            },
            Row {
                cve_id: "CVE-2021-44228".to_owned(),
                value: "0.94358".to_owned()
            },
            Row {
                cve_id: "CVE-2023-21178".to_owned(),
                value: "0.00054".to_owned()
            }
        ]
    );
    let crlf = VALID.replace('\n', "\r\n");
    assert_eq!(parse(crlf.as_bytes()).unwrap(), scores, "CRLF lines");
}

#[test]
fn scores_that_fail_any_check_are_refused_whole() {
    let refused = [
        (
            "model comment",
            VALID.replacen("#model_version:", "#model:", 1),
        ),
        ("model comment", VALID.replacen("v2026.06.15", "", 1)),
        (
            "score_date",
            VALID.replacen("2026-12-11T12:00:20Z", "yesterday", 1),
        ),
        (
            "header",
            VALID.replacen("cve,epss,percentile", "cve,epss", 1),
        ),
        ("outside [0, 1]", VALID.replacen("0.94358", "1.2", 1)),
        ("outside [0, 1]", VALID.replacen("0.94358", "-0.1", 1)),
        ("outside [0, 1]", VALID.replacen("0.94358", "NaN", 1)),
        ("outside [0, 1]", VALID.replacen("0.94358", "", 1)),
        ("outside [0, 1]", VALID.replacen("0.8921", "1e3", 1)),
        ("outside [0, 1]", VALID.replacen("0.8921", "-1e-3", 1)),
        ("outside [0, 1]", VALID.replacen("0.8921", "inf", 1)),
        ("three values", VALID.replacen(",0.8921", "", 1)),
        ("three values", format!("{VALID}\n")),
        ("CVE ID", VALID.replacen("CVE-1999-0001", "GHSA-x", 1)),
        (
            "twice",
            VALID.replacen("CVE-1999-0001", "CVE-2021-44228", 1),
        ),
        (
            "no scores",
            "#model_version:v1,score_date:2026-12-11T12:00:20Z\ncve,epss,percentile\n".to_owned(),
        ),
    ];
    for (reason, csv) in refused {
        match parse(csv.as_bytes()) {
            Err(Error::Invalid(message)) => assert!(message.contains(reason), "{message}"),
            other => panic!("{csv:?}: {other:?}"),
        }
    }
}

#[test]
fn a_truncated_or_oversized_gzip_is_refused() {
    let packed = gzip(VALID.as_bytes());
    let truncated = &packed[..packed.len() - 9];
    let unpack = |bytes: &[u8], limit| gunzip(bytes, limit).map_err(|error| error.to_string());
    assert!(
        unpack(truncated, UNPACKED_LIMIT)
            .unwrap_err()
            .contains("does not gunzip")
    );
    assert!(unpack(b"not gzip", UNPACKED_LIMIT).is_err());
    let size = VALID.len() as u64;
    assert!(unpack(&packed, size - 1).unwrap_err().contains("more than"));
    assert_eq!(unpack(&packed, size).unwrap(), VALID.as_bytes());
}

#[test]
fn a_gzip_of_several_members_unpacks_whole() {
    let (first, second) = VALID.split_at(VALID.len() / 2);
    let members = [gzip(first.as_bytes()), gzip(second.as_bytes())].concat();
    let unpacked = gunzip(&members, UNPACKED_LIMIT).unwrap();
    assert_eq!(unpacked, VALID.as_bytes());
    assert_eq!(parse(&unpacked).unwrap().rows.len(), 3);
}

#[test]
fn a_long_line_header_or_id_is_quoted_cut() {
    let long = "x".repeat(10_000);
    let documents = [
        format!("#{long}\n"),
        VALID.replacen("cve,epss,percentile", &long, 1),
        VALID.replacen("CVE-1999-0001", &long, 1),
        VALID.replacen("2026-12-11T12:00:20Z", &long, 1),
    ];
    for csv in documents {
        let Err(Error::Invalid(message)) = parse(csv.as_bytes()) else {
            panic!("refused");
        };
        assert!(message.contains(&long[..90]), "{message}");
        assert!(
            message.contains('…') && !message.contains(&long[..121]),
            "{message}"
        );
        assert!(message.len() < 250, "{message}");
    }
}

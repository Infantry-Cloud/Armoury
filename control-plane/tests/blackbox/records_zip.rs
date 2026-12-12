//! The CVE List release zips of the records stub: a baseline (a zip in a zip) and an end-of-day delta.

use std::io::{Cursor, Write};

use serde_json::{Value, json};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use super::TestResult;

pub fn zip_of(members: &[(String, Vec<u8>)], method: CompressionMethod) -> TestResult<Vec<u8>> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let mut options = SimpleFileOptions::default().compression_method(method);
    if method == CompressionMethod::Deflated {
        options = options.compression_level(Some(1));
    }
    for (name, bytes) in members {
        writer.start_file(name.as_str(), options)?;
        writer.write_all(bytes)?;
    }
    Ok(writer.finish()?.into_inner())
}

fn member(record: &Value) -> (String, Vec<u8>) {
    let id = record["cveMetadata"]["cveId"].as_str().unwrap_or_default();
    (format!("cves/x/{id}.json"), record.to_string().into_bytes())
}

/// A baseline holding `records` and `filler` more `REJECTED` records (`CVE-1999-1000000` on).
pub fn baseline(records: &[Value], filler: usize) -> TestResult<Vec<u8>> {
    let mut members: Vec<(String, Vec<u8>)> = records.iter().map(member).collect();
    for n in 0..filler {
        let id = format!("CVE-1999-{}", 1_000_000 + n);
        let rejected = json!({ "dataType": "CVE_RECORD",
            "cveMetadata": { "cveId": id, "state": "REJECTED" } });
        members.push((
            format!("cves/1999/1xxx/{id}.json"),
            rejected.to_string().into_bytes(),
        ));
    }
    members.push(("cves/delta.json".to_owned(), b"{}".to_vec()));
    let inner = zip_of(&members, CompressionMethod::Stored)?;
    zip_of(
        &[("cves.zip".to_owned(), inner)],
        CompressionMethod::Deflated,
    )
}

/// A delta holding `records` as `deltaCves/<id>.json`.
pub fn delta(records: &[Value]) -> TestResult<Vec<u8>> {
    let members: Vec<_> = records
        .iter()
        .map(|record| {
            let (name, bytes) = member(record);
            (name.replace("cves/x/", "deltaCves/"), bytes)
        })
        .collect();
    zip_of(&members, CompressionMethod::Deflated)
}

//! The OSV API calls of a fleet-scoped check: `querybatch` for the fleet's packages, following each
//! page, and `GET /v1/vulns/{id}` eight at a time, where 404 is a miss and not a failure.

use std::time::Duration;

use futures::{StreamExt, TryStreamExt, stream};
use reqwest::{StatusCode, Url, header::CONTENT_TYPE};
use serde_json::json;

use super::{ANSWER_LIMIT, Listed, Query, RECORD_LIMIT, Record, answer, parse};
use crate::enrichment::{Error, update};

/// The API takes at most 1,000 queries per request.
const QUERIES_PER_REQUEST: usize = 1000;
const CONCURRENT_GETS: usize = 8;
/// More pages than this means an answer that never ends.
const MAX_PAGES: usize = 100;
/// A GET that meets a 429, a 5xx or a timeout is asked again at most this often.
const RETRIES: u32 = 2;
const RETRY_PAUSE: Duration = Duration::from_secs(2);

/// A record and its bytes as OSV served them.
pub type Fetched = (Record, Vec<u8>);

/// Every vulnerability the queries list, each page followed.
pub async fn listed(
    http: &reqwest::Client,
    api: &Url,
    queries: Vec<Query>,
) -> Result<Vec<Listed>, Error> {
    let url = endpoint(api, &["v1", "querybatch"])?;
    let mut pending: Vec<(Query, Option<String>)> =
        queries.into_iter().map(|query| (query, None)).collect();
    let mut found = Vec::new();
    for _ in 0..MAX_PAGES {
        let mut next = Vec::new();
        for chunk in pending.chunks(QUERIES_PER_REQUEST) {
            let queries: Vec<_> = chunk
                .iter()
                .map(|(query, token)| query.json(token.as_deref()))
                .collect();
            let request = http
                .post(url.clone())
                .header(CONTENT_TYPE, "application/json")
                .body(json!({ "queries": queries }).to_string());
            let response =
                update::respond(request, &url, ANSWER_LIMIT, update::DOWNLOAD_TIMEOUT).await?;
            let bytes = update::body(response, ANSWER_LIMIT).await?;
            for ((query, _), (listed, token)) in chunk.iter().zip(answer(&bytes, chunk.len())?) {
                found.extend(listed);
                if let Some(token) = token {
                    next.push((query.clone(), Some(token)));
                }
            }
        }
        pending = next;
        if pending.is_empty() {
            return Ok(found);
        }
    }
    Err(Error::Invalid(format!(
        "the OSV query answer has more than {MAX_PAGES} pages"
    )))
}

/// The record of each ID that OSV has, and the IDs it answered 404 for; the first failure stops the rest.
pub async fn fetch(
    http: &reqwest::Client,
    api: &Url,
    ids: Vec<String>,
) -> Result<(Vec<Record>, Vec<String>), Error> {
    fetch_raw(http, api, ids, |(record, _)| record).await
}

/// As `fetch`, with `keep` applied to each record and its bytes as OSV served them as it arrives, so
/// a caller that needs no bytes holds none (an offline bundle keeps them).
pub async fn fetch_raw<T>(
    http: &reqwest::Client,
    api: &Url,
    ids: Vec<String>,
    keep: impl Fn(Fetched) -> T + Copy,
) -> Result<(Vec<T>, Vec<String>), Error> {
    let answers: Vec<(String, Option<T>)> = stream::iter(ids)
        .map(|id| async move {
            let record = get(http, api, &id).await?.map(keep);
            Ok::<_, Error>((id, record))
        })
        .buffer_unordered(CONCURRENT_GETS)
        .try_collect()
        .await?;
    let (mut records, mut missed) = (Vec::new(), Vec::new());
    for (id, answer) in answers {
        match answer {
            Some(record) => records.push(record),
            None => missed.push(id),
        }
    }
    Ok((records, missed))
}

/// The record of `id` and its bytes, None on 404; a 429, a 5xx or a timeout is asked again after a pause.
async fn get(http: &reqwest::Client, api: &Url, id: &str) -> Result<Option<Fetched>, Error> {
    let url = endpoint(api, &["v1", "vulns", id])?;
    let mut retries = 0;
    let sent = loop {
        let sent = http
            .get(url.clone())
            .timeout(update::DOWNLOAD_TIMEOUT)
            .send()
            .await;
        let transient = match &sent {
            Ok(response) => {
                response.status() == StatusCode::TOO_MANY_REQUESTS
                    || response.status().is_server_error()
            }
            Err(error) => error.is_timeout(),
        };
        if !transient || retries == RETRIES {
            break sent;
        }
        retries += 1;
        tokio::time::sleep(RETRY_PAUSE).await;
    };
    let response = match update::checked(sent, &url, RECORD_LIMIT) {
        Err(Error::NotPublished(_)) => return Ok(None),
        response => response?,
    };
    let bytes = update::body(response, RECORD_LIMIT).await?;
    Ok(Some((parse(id, &bytes)?, bytes)))
}

/// `api` with `segments` appended, each percent-encoded (OSV IDs may hold `:`).
fn endpoint(api: &Url, segments: &[&str]) -> Result<Url, Error> {
    let mut url = api.clone();
    url.path_segments_mut()
        .map_err(|()| Error::Download("the OSV API URL cannot take a path".to_owned()))?
        .pop_if_empty()
        .extend(segments);
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_one_encoded_path_segment() {
        let api = Url::parse("https://api.osv.dev/").unwrap();
        assert_eq!(
            endpoint(&api, &["v1", "vulns", "openSUSE-SU-2024:0001-1"])
                .unwrap()
                .as_str(),
            "https://api.osv.dev/v1/vulns/openSUSE-SU-2024:0001-1"
        );
        assert_eq!(
            endpoint(&api, &["v1", "vulns", "a/b"]).unwrap().as_str(),
            "https://api.osv.dev/v1/vulns/a%2Fb"
        );
    }
}

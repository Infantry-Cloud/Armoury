//! Story 4.10: the registry stub accepts a push, so the real `cosign sign` writes its signature to
//! it: blob uploads (`POST`, `PATCH`, `PUT ?digest=`) and manifests by tag or digest.

use std::collections::BTreeMap;

use super::{
    registry_image::{Image, Served, sha256},
    registry_stub::{RegistryStub, Reply, errors, reply},
};

/// The blob uploads that are open, by their ID.
#[derive(Default)]
pub(super) struct Uploads {
    open: BTreeMap<u64, Vec<u8>>,
    next: u64,
}

/// A request that writes: its method, its path after `/v2/`, the `digest` parameter and its body.
pub(super) struct Push<'a> {
    pub method: &'a str,
    pub rest: &'a str,
    pub digest: Option<String>,
    pub content_type: &'a str,
    pub body: Vec<u8>,
}

/// The answer to a write, as the distribution specification gives it.
pub(super) fn answer(
    push: Push<'_>,
    uploads: &mut Uploads,
    served: &mut Served,
    tags: &mut BTreeMap<String, Vec<(String, String)>>,
) -> Reply {
    if let Some((repository, reference)) = push.rest.split_once("/manifests/") {
        if push.method != "PUT" {
            return reply("405 Method Not Allowed", errors("UNSUPPORTED"));
        }
        let digest = served.pushed_manifest(push.body, push.content_type);
        if reference.starts_with("sha256:") && reference != digest {
            return reply("400 Bad Request", errors("DIGEST_INVALID"));
        }
        if !reference.starts_with("sha256:") {
            let tags = tags.entry(repository.to_owned()).or_default();
            tags.retain(|(name, _)| name != reference);
            tags.push((reference.to_owned(), digest.clone()));
        }
        return created(format!("/v2/{repository}/manifests/{digest}"), digest);
    }
    let Some((repository, upload)) = push.rest.split_once("/blobs/uploads/") else {
        return reply("405 Method Not Allowed", errors("UNSUPPORTED"));
    };
    let location = |id: u64| format!("/v2/{repository}/blobs/uploads/{id}");
    if push.method == "POST" {
        uploads.next += 1;
        uploads.open.insert(uploads.next, push.body);
        return accepted(location(uploads.next), 0);
    }
    let Some(id) = upload.parse::<u64>().ok() else {
        return reply("404 Not Found", errors("BLOB_UPLOAD_UNKNOWN"));
    };
    let Some(bytes) = uploads.open.get_mut(&id) else {
        return reply("404 Not Found", errors("BLOB_UPLOAD_UNKNOWN"));
    };
    bytes.extend_from_slice(&push.body);
    match push.method {
        "PATCH" => accepted(location(id), bytes.len()),
        "PUT" => {
            let blob = uploads.open.remove(&id).unwrap_or_default();
            if push.digest.as_deref() != Some(sha256(&blob).as_str()) {
                return reply("400 Bad Request", errors("DIGEST_INVALID"));
            }
            let digest = served.pushed_blob(blob);
            created(format!("/v2/{repository}/blobs/{digest}"), digest)
        }
        _ => reply("405 Method Not Allowed", errors("UNSUPPORTED")),
    }
}

fn accepted(location: String, received: usize) -> Reply {
    Reply {
        status: "202 Accepted",
        headers: vec![
            ("Location", location),
            ("Range", format!("0-{}", received.saturating_sub(1))),
        ],
        body: Vec::new(),
    }
}

fn created(location: String, digest: String) -> Reply {
    Reply {
        status: "201 Created",
        headers: vec![("Location", location), ("Docker-Content-Digest", digest)],
        body: Vec::new(),
    }
}

/// A request body in the chunked transfer coding, as Go clients send a blob of unknown length.
pub(super) fn chunked(reader: &mut impl std::io::BufRead) -> std::io::Result<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let mut size = String::new();
        reader.read_line(&mut size)?;
        let size = size.split(';').next().unwrap_or_default().trim();
        let size = usize::from_str_radix(size, 16)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
        let mut chunk = vec![0; size + 2];
        reader.read_exact(&mut chunk)?;
        chunk.truncate(size);
        if size == 0 {
            return Ok(body);
        }
        body.extend_from_slice(&chunk);
    }
}

impl RegistryStub {
    /// The digest that `tag` names in `repository`.
    pub fn tagged(&self, repository: &str, tag: &str) -> Option<String> {
        self.tags_of(repository)
            .into_iter()
            .find(|(name, _)| name == tag)
            .map(|(_, digest)| digest)
    }

    /// Every tag of `repository` that starts with `prefix`, as (tag, digest).
    pub fn tags_from(&self, repository: &str, prefix: &str) -> Vec<(String, String)> {
        let mut tags = self.tags_of(repository);
        tags.retain(|(name, _)| name.starts_with(prefix));
        tags
    }

    /// Points `tag` at `digest`, which the stub serves already.
    pub fn tag(&self, repository: &str, tag: &str, digest: &str) {
        let mut tags = self.tags_of(repository);
        tags.retain(|(name, _)| name != tag);
        tags.push((tag.to_owned(), digest.to_owned()));
        let tags: Vec<(&str, String)> = tags
            .iter()
            .map(|(name, digest)| (name.as_str(), digest.clone()))
            .collect();
        self.repository(repository, &tags);
    }

    /// Serves `image` by its digest only, as a pushed referrer is. Call it before the connection
    /// exists: the image has a tag for a moment.
    pub fn untagged(&self, repository: &str, image: &Image) {
        self.image(repository, "untagged", image);
        self.untag(repository, "untagged");
    }
}

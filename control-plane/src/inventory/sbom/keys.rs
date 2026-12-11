//! The match keys of an SBOM's packages (Story 4.2): every name Grype 0.122.1 can match a package
//! on, normalised, so a DB delta can select the SBOMs it touches through one GIN index.

use std::collections::BTreeSet;

/// Longer keys are cut here on both sides, so a GIN index entry (about 2.7 kB) still fits.
const KEY_LIMIT: usize = 2000;

/// One normaliser for both sides: lowercase, each run of `-`, `_` and `.` becomes `-`, no NUL,
/// at most `KEY_LIMIT` bytes.
pub fn match_key(value: &str) -> String {
    let mut key = String::with_capacity(value.len());
    let mut in_run = false;
    for character in value.chars().filter(|character| *character != '\0') {
        if matches!(character, '-' | '_' | '.') {
            if !in_run {
                key.push('-');
            }
            in_run = true;
        } else {
            key.extend(character.to_lowercase());
            in_run = false;
        }
        if key.len() >= KEY_LIMIT {
            break;
        }
    }
    let cut = (0..=KEY_LIMIT.min(key.len()))
        .rev()
        .find(|at| key.is_char_boundary(*at));
    key.truncate(cut.unwrap_or(0));
    key
}

/// The keys of one name: its own, and the name without a Root.io prefix, since Grype 0.122.1
/// matches a Root.io package on both (`rootio-`, `io.root.`, npm `@rootio/<scope>__<name>`).
pub fn match_keys(value: &str) -> impl Iterator<Item = String> + use<> {
    let bare = if let Some(npm) = value.strip_prefix("@rootio/") {
        Some(match npm.split_once("__") {
            Some((scope, name)) if !scope.is_empty() => format!("@{scope}/{name}"),
            _ => npm.to_owned(),
        })
    } else {
        ["rootio-", "rootio_", "io.root."]
            .iter()
            .find_map(|prefix| value.strip_prefix(prefix))
            .map(str::to_owned)
    };
    std::iter::once(match_key(value))
        .chain(bare.map(|bare| match_key(&bare)))
        .filter(|key| !key.is_empty())
}

/// The product of a CPE 2.3 formatted string (`cpe:2.3:a:<vendor>:<product>:…`), unescaped.
pub fn cpe_product(cpe: &str) -> Option<String> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut escaped = false;
    for character in cpe.chars() {
        match character {
            _ if escaped => {
                field.push(character);
                escaped = false;
            }
            '\\' => escaped = true,
            ':' => fields.push(std::mem::take(&mut field)),
            _ => field.push(character),
        }
    }
    fields.push(field);
    let product = fields.get(4)?;
    (fields.first().map(String::as_str) == Some("cpe")
        && !matches!(product.as_str(), "" | "*" | "-"))
    .then(|| product.clone())
}

/// The keys of one package: its name, the purl name, `namespace/name` and `namespace:name`, the
/// purl `upstream` source, each CPE product and `also` (the Java names from the SBOM metadata).
pub fn package_keys(
    name: &str,
    purl: Option<&str>,
    cpes: &[String],
    also: &[String],
    keys: &mut BTreeSet<String>,
) {
    let mut add = |value: &str| keys.extend(match_keys(value));
    add(name);
    if let Some(purl) = purl.and_then(Purl::parse) {
        add(&purl.name);
        if let Some(namespace) = &purl.namespace {
            add(&format!("{namespace}/{}", purl.name));
            add(&format!("{namespace}:{}", purl.name));
        }
        if let Some(upstream) = purl.upstream.as_deref().map(source_name) {
            add(upstream);
        }
    }
    for product in cpes.iter().filter_map(|cpe| cpe_product(cpe)) {
        add(&product);
    }
    for name in also {
        add(name);
    }
}

/// Syft 1.x writes `{"cpe": …, "source": …}`; older versions wrote the string alone.
pub(super) fn cpe_texts<'de, D: serde::Deserializer<'de>>(
    from: D,
) -> Result<Vec<String>, D::Error> {
    let value = <serde_json::Value as serde::Deserialize>::deserialize(from)?;
    let texts = value.as_array().into_iter().flatten().filter_map(|cpe| {
        cpe.as_str()
            .or_else(|| cpe.get("cpe").and_then(serde_json::Value::as_str))
    });
    Ok(texts.map(str::to_owned).collect())
}

/// Grype 0.122.1's Java names from Syft's metadata: `<pom groupId>:<pom artifactId>` and
/// `<pom groupId>:<manifest Name>`.
pub(super) fn java_names<'de, D: serde::Deserializer<'de>>(
    from: D,
) -> Result<Vec<String>, D::Error> {
    let value = <serde_json::Value as serde::Deserialize>::deserialize(from)?;
    let text = |pointer: &str| value.pointer(pointer).and_then(serde_json::Value::as_str);
    let Some(group) = text("/pomProperties/groupId").filter(|group| !group.is_empty()) else {
        return Ok(Vec::new());
    };
    let main = value.pointer("/manifest/main");
    let manifest_name = main.and_then(|main| match main {
        serde_json::Value::Array(pairs) => pairs
            .iter()
            .find(|pair| pair.get("key").and_then(serde_json::Value::as_str) == Some("Name"))
            .and_then(|pair| pair.get("value")?.as_str()),
        other => other.get("Name")?.as_str(),
    });
    let names = [text("/pomProperties/artifactId"), manifest_name];
    Ok(names
        .into_iter()
        .flatten()
        .filter(|name| !name.is_empty())
        .map(|name| format!("{group}:{name}"))
        .collect())
}

/// The parts of a purl the keys use, URL-decoded.
#[derive(Debug, PartialEq, Eq)]
struct Purl {
    namespace: Option<String>,
    name: String,
    upstream: Option<String>,
}

impl Purl {
    fn parse(purl: &str) -> Option<Self> {
        let rest = purl.strip_prefix("pkg:")?;
        let rest = rest.split('#').next().unwrap_or_default();
        let (path, qualifiers) = rest.split_once('?').unwrap_or((rest, ""));
        // The version follows the last `@`; a scoped npm name encodes its own `@` as `%40`.
        let path = path.rsplit_once('@').map_or(path, |(path, _)| path);
        let mut segments: Vec<String> = path.split('/').map(decode).collect();
        let name = segments.pop().filter(|name| !name.is_empty())?;
        let namespace = (segments.len() > 1).then(|| segments[1..].join("/"));
        let upstream = qualifiers
            .split('&')
            .find_map(|pair| pair.strip_prefix("upstream="))
            .map(decode);
        Some(Self {
            namespace,
            name,
            upstream,
        })
    }
}

/// The source package's name: a deb `name@version` loses its version, an rpm
/// `name-version-release.src.rpm` its version and release.
fn source_name(upstream: &str) -> &str {
    let name = upstream.split('@').next().unwrap_or(upstream);
    match name.strip_suffix(".src.rpm") {
        Some(rpm) => rpm.rsplitn(3, '-').nth(2).unwrap_or(rpm),
        None => name,
    }
}

/// Percent-decoding; an invalid escape stays as it is.
fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escape = (bytes[index] == b'%')
            .then(|| value.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escape {
            Some(byte) => {
                decoded.push(byte);
                index += 3;
            }
            None => {
                decoded.push(bytes[index]);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

#[cfg(test)]
mod tests;

//! HTML pages without a parser dependency: the anchors of a PEP 503 page or a directory listing.

/// Each `<a href=…>text</a>` of a PEP 503 page or a listing, with `&amp;` decoded; tag and attribute names in
/// any case, values in either quote, and a `>` inside a quoted value.
pub fn anchors(html: &str) -> Vec<(String, String)> {
    let decode = |text: &str| text.replace("&amp;", "&").trim().to_owned();
    // ASCII lower-casing keeps every byte offset, so offsets found in `lower` slice `html`.
    let lower = html.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(open) = lower.get(at..).and_then(|rest| rest.find("<a")) {
        let start = at + open + 2;
        at = start;
        if !lower[start..].starts_with(|next: char| next.is_ascii_whitespace()) {
            continue;
        }
        let Some(end) = tag_end(&html[start..]).map(|offset| start + offset) else {
            break;
        };
        let Some(close) = lower[end..].find("</a").map(|offset| end + offset) else {
            break;
        };
        at = close;
        if let Some(href) = attribute(&html[start..end], "href") {
            found.push((decode(href), decode(&html[end + 1..close])));
        }
    }
    found
}

/// The offset of the `>` that ends a tag, outside quoted values.
fn tag_end(tag: &str) -> Option<usize> {
    let mut quote = None;
    for (offset, byte) in tag.bytes().enumerate() {
        match (quote, byte) {
            (None, b'>') => return Some(offset),
            (None, b'"' | b'\'') => quote = Some(byte),
            (Some(open), _) if open == byte => quote = None,
            _ => {}
        }
    }
    None
}

/// The value of the attribute `wanted` (any case) in a tag's attribute text.
fn attribute<'a>(mut rest: &'a str, wanted: &str) -> Option<&'a str> {
    loop {
        rest = rest.trim_start_matches(|next: char| next.is_ascii_whitespace() || next == '/');
        let name_end = rest
            .find(|next: char| next.is_ascii_whitespace() || next == '=')
            .unwrap_or(rest.len());
        let name = &rest[..name_end];
        rest = rest[name_end..].trim_start();
        let value = match rest.strip_prefix('=') {
            Some(after) => {
                let after = after.trim_start();
                let (value, remaining) = match after.chars().next() {
                    Some(quote @ ('"' | '\'')) => after[1..].split_once(quote)?,
                    _ => after.split_at(
                        after
                            .find(|next: char| next.is_ascii_whitespace())
                            .unwrap_or(after.len()),
                    ),
                };
                rest = remaining;
                Some(value)
            }
            None if name.is_empty() => return None,
            None => None,
        };
        if name.eq_ignore_ascii_case(wanted) {
            return value;
        }
    }
}

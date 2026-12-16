//! The fleet-mode exclusion list (`ARMOURY_OSV_EXCLUDE`, Story 4.12): purl prefixes whose packages
//! are never sent to OSV nor written into a scope manifest.

use percent_encoding::percent_decode_str;

use super::escaped;

/// The purl prefixes, each percent-decoded and in ASCII lower case.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exclusion {
    prefixes: Vec<String>,
}

impl Exclusion {
    /// The list when each entry is a purl prefix: `pkg:<type>/`, valid percent escapes, no `?` or `#`.
    /// Only this refusal quotes an entry, because the operator wrote it.
    pub fn parse(entries: &[String]) -> Result<Self, String> {
        let prefixes = entries
            .iter()
            .map(|entry| {
                prefix(entry).ok_or_else(|| {
                    format!("the entry {entry:?} is not a purl prefix (pkg:<type>/...)")
                })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { prefixes })
    }

    pub fn len(&self) -> usize {
        self.prefixes.len()
    }

    /// The index of the first prefix that the decoded `purl` starts with, ignoring ASCII case.
    /// NOTE: an undecodable purl is compared lossily; over-exclusion is the safe side.
    fn matching(&self, purl: &str) -> Option<usize> {
        if self.prefixes.is_empty() {
            return None;
        }
        let decoded = percent_decode_str(purl)
            .decode_utf8_lossy()
            .to_ascii_lowercase();
        self.prefixes
            .iter()
            .position(|prefix| decoded.starts_with(prefix.as_str()))
    }

    /// The purls not excluded, and counts only: those left out and the prefixes that matched none.
    pub fn keep(&self, purls: Vec<String>) -> Kept {
        let total = purls.len();
        let mut used = vec![false; self.prefixes.len()];
        let purls: Vec<String> = purls
            .into_iter()
            .filter(|purl| match self.matching(purl) {
                Some(index) => {
                    used[index] = true;
                    false
                }
                None => true,
            })
            .collect();
        Kept {
            left_out: total - purls.len(),
            unused: used.iter().filter(|used| !**used).count(),
            purls,
        }
    }
}

/// What `Exclusion::keep` leaves: the purls to ask, and counts that a log may give.
#[derive(Debug, PartialEq, Eq)]
pub struct Kept {
    pub purls: Vec<String>,
    pub left_out: usize,
    /// Prefixes that matched no purl: a typo such as `pkg:go/` for `pkg:golang/` shows here.
    pub unused: usize,
}

impl Kept {
    /// Logs the counts, never a purl or a prefix; `what` names the caller.
    pub fn log(&self, what: &str) {
        if self.left_out > 0 || self.unused > 0 {
            tracing::info!(
                feed = "osv",
                excluded = self.left_out,
                unused_prefixes = self.unused,
                "{what}: packages on the exclusion list are left out"
            );
        }
    }
}

/// The decoded, lower-case prefix of `entry`; None when it is no purl prefix.
fn prefix(entry: &str) -> Option<String> {
    let (scheme, rest) = (entry.get(..4)?, entry.get(4..)?);
    let (kind, _) = rest.split_once('/')?;
    let type_ok = kind.starts_with(|first: char| first.is_ascii_alphabetic())
        && kind
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || ".+-".contains(character));
    // NOTE: a space or control character would make a prefix that never matches, a silent leak.
    let plain = !entry
        .chars()
        .any(|character| character.is_whitespace() || character.is_control());
    let well_formed = scheme.eq_ignore_ascii_case("pkg:")
        && type_ok
        && plain
        && !entry.contains(['?', '#'])
        && escaped(entry);
    well_formed.then(|| {
        percent_decode_str(entry)
            .decode_utf8_lossy()
            .to_ascii_lowercase()
    })
}

#[cfg(test)]
mod tests {
    use super::{Exclusion, Kept};

    impl Exclusion {
        fn excludes(&self, purl: &str) -> bool {
            self.matching(purl).is_some()
        }
    }

    fn exclusion(entries: &[&str]) -> Result<Exclusion, String> {
        Exclusion::parse(
            &entries
                .iter()
                .map(|entry| (*entry).to_owned())
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn an_entry_that_is_not_a_purl_prefix_is_refused_by_name() {
        for refused in [
            "npm/@acme/",
            "pkg:/x",
            "pkg:npm",
            "pkg:",
            "",
            "pkg:1npm/x",
            "pkg:n_pm/x",
            "pkg:npm/@acme/?arch=x",
            "pkg:npm/@acme/#sub",
            "pkg:npm/%zzacme/",
            "pkg:npm/%4",
            "pkg:npm/%ff/",
            "pkg:npm/@acme/ ",
            "pkg:npm/@ac me/",
            "pkg:npm/@acme/\n",
            "pkg:npm/@acme/\t",
        ] {
            let reason = exclusion(&["pkg:npm/ok/", refused]).unwrap_err();
            assert!(reason.contains(&format!("{refused:?}")), "{reason}");
        }
        for accepted in [
            "pkg:npm/",
            "PKG:NPM/@Acme/",
            "pkg:golang/git.corp.internal/",
            "pkg:c++/x",
        ] {
            assert_eq!(exclusion(&[accepted]).unwrap().len(), 1, "{accepted}");
        }
        assert_eq!(exclusion(&[]).unwrap(), Exclusion::default());
    }

    #[test]
    fn a_prefix_matches_decoded_and_without_ascii_case() {
        let list = exclusion(&[
            "pkg:npm/@acme/",
            "pkg:golang/git.corp.internal/",
            "pkg:apk/alpine/musl@",
        ])
        .unwrap();
        for excluded in [
            "pkg:npm/%40acme/billing@2.3.1",
            "pkg:npm/@acme/billing@2.3.1",
            "pkg:NPM/%40ACME/billing@1",
            "pkg:golang/git.corp.internal/team/svc@v1.0.0",
            "pkg:golang/git%2Ecorp.internal/x@v1",
            "pkg:apk/alpine/musl@1.2.4-r2?arch=x86_64&distro=alpine-3.19.1",
        ] {
            assert!(list.excludes(excluded), "{excluded}");
        }
        for kept in [
            "pkg:npm/acme/billing@1",
            "pkg:npm/lib@1.0.0",
            "pkg:pypi/%40acme/x@1",
            "pkg:golang/github.com/x/y@v1",
        ] {
            assert!(!list.excludes(kept), "{kept}");
        }
        // Two prefixes match no purl here: a typo such as `pkg:go/` shows as a count.
        let kept = list.keep(vec![
            "pkg:npm/lib@1.0.0".to_owned(),
            "pkg:npm/%40acme/billing@2.3.1".to_owned(),
            "pkg:npm/@acme/other@1".to_owned(),
        ]);
        let expected = Kept {
            purls: vec!["pkg:npm/lib@1.0.0".to_owned()],
            left_out: 2,
            unused: 2,
        };
        assert_eq!(kept, expected);
        let whole_type = exclusion(&["pkg:npm/"]).unwrap();
        assert!(whole_type.excludes("pkg:npm/lib@1.0.0") && !whole_type.excludes("pkg:npmx/a@1"));
        assert!(!Exclusion::default().excludes("pkg:npm/lib@1.0.0"));
    }
}

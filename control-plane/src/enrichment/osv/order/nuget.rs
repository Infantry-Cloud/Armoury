//! NuGet's version order (`NuGetVersion` of NuGet.Versioning 6.14): one to four numbers, then SemVer
//! prerelease labels compared without case; build metadata is ignored.

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    numbers: [i32; 4],
    release: Release,
}

/// A prerelease is before its release.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Release {
    Pre(Vec<Label>),
    Final,
}

/// A numeric label is before a text one.
/// NOTE: NuGet reads a label as a 32-bit integer, so a longer number is text and `-1` a number.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Label {
    Number(i32),
    Text(String),
}

fn is_label(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn label(text: &str) -> Option<Label> {
    let zero_led =
        text.len() > 1 && text.starts_with('0') && text.bytes().all(|byte| byte.is_ascii_digit());
    if !is_label(text) || zero_led {
        return None;
    }
    Some(match text.parse() {
        Ok(number) => Label::Number(number),
        Err(_) => Label::Text(text.to_ascii_lowercase()),
    })
}

fn number(text: &str) -> Option<i32> {
    // `parse` alone takes a sign.
    text.bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| text.parse().ok())?
}

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let text = match text.split_once('+') {
            Some((_, metadata)) if !metadata.split('.').all(is_label) => return None,
            Some((version, _)) => version,
            None => text,
        };
        let (version, release) = match text.split_once('-') {
            Some((version, labels)) => {
                let labels = labels.split('.').map(label).collect::<Option<_>>()?;
                (version, Release::Pre(labels))
            }
            None => (text, Release::Final),
        };
        let mut numbers = [0; 4];
        for (place, part) in version.split('.').enumerate() {
            *numbers.get_mut(place)? = number(part)?;
        }
        Some(Self { numbers, release })
    }
}

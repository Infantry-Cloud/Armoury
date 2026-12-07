//! The issue sentence (Q2): the first sentence of the record's description, cut on the server, unchanged.

/// Up to and including the first `.`, `!` or `?` that whitespace or the end follows, else the whole
/// trimmed description; None when it is empty.
/// ponytail: an abbreviation ("e.g. ") ends the sentence early; a language-aware splitter is the upgrade.
pub fn first(description: &str) -> Option<&str> {
    let text = description.trim();
    if text.is_empty() {
        return None;
    }
    let mut characters = text.char_indices().peekable();
    while let Some((at, character)) = characters.next() {
        let ends = matches!(character, '.' | '!' | '?');
        if ends
            && characters
                .peek()
                .is_none_or(|(_, next)| next.is_whitespace())
        {
            return text.get(..at + character.len_utf8());
        }
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::first;

    #[test]
    fn the_sentence_ends_at_the_first_stop_that_whitespace_or_the_end_follows() {
        let cases = [
            (
                "Apache Log4j2 JNDI features do not protect. Second one.",
                Some("Apache Log4j2 JNDI features do not protect."),
            ),
            ("  Padded!\nNext line  ", Some("Padded!")),
            ("Is it? Yes.", Some("Is it?")),
            // A stop inside a version or a URL does not end it.
            (
                "Before 2.17.1 at example.com/x.y it fails",
                Some("Before 2.17.1 at example.com/x.y it fails"),
            ),
            ("Ends at the end.", Some("Ends at the end.")),
            // The known ceiling: an abbreviation ends the sentence early.
            (
                "Use a flag, e.g. --safe, to stop it.",
                Some("Use a flag, e.g."),
            ),
            ("Ünïcode café… done. More", Some("Ünïcode café… done.")),
            ("   ", None),
            ("", None),
        ];
        for (description, expected) in cases {
            assert_eq!(first(description), expected, "{description:?}");
        }
    }
}

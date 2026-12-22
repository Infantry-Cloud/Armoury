//! Maven's version order: `ComparableVersion` of Maven 3.9, kept as one flat list, so no version text
//! makes it recurse.

use std::cmp::Ordering;

/// Maven's known qualifiers, lowest first; the empty one is the release itself.
const QUALIFIERS: [&str; 7] = ["alpha", "beta", "milestone", "rc", "snapshot", "", "sp"];
const RELEASE: usize = 5;

#[derive(Clone, Debug)]
enum Item {
    Number(Number),
    Qualifier(Qualifier),
    /// The sublist that Maven opens at a `-` or between a digit and a letter: it holds every later
    /// item, because Maven never closes one before the end of the text.
    Sublist,
}

/// A number of any length, compared as Maven's int, long and big integer classes: an all-zero text
/// keeps its length, which decides the class.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Number {
    class: u8,
    length: usize,
    digits: String,
}

/// A known qualifier by its place in `QUALIFIERS`, before every other text.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Qualifier {
    Known(usize),
    Other(String),
}

#[derive(Clone, Debug)]
pub struct Version(Vec<Item>);

impl Number {
    fn new(text: &str) -> Self {
        let digits = text.trim_start_matches('0');
        let length = if digits.is_empty() {
            text.len()
        } else {
            digits.len()
        };
        Self {
            class: match length {
                0..=9 => 0,
                10..=18 => 1,
                _ => 2,
            },
            length: digits.len(),
            digits: digits.to_owned(),
        }
    }
}

impl Qualifier {
    fn new(text: &str, before_digit: bool) -> Self {
        let text = match text {
            "a" if before_digit => "alpha",
            "b" if before_digit => "beta",
            "m" if before_digit => "milestone",
            "ga" | "final" | "release" => "",
            "cr" => "rc",
            text => text,
        };
        match QUALIFIERS.iter().position(|known| *known == text) {
            Some(place) => Self::Known(place),
            None => Self::Other(text.to_owned()),
        }
    }
}

impl Item {
    fn new(text: &str, is_digit: bool) -> Self {
        if is_digit {
            Self::Number(Number::new(text))
        } else {
            Self::Qualifier(Qualifier::new(text, false))
        }
    }

    /// This item against the end of the other version: `1.0` is `1`, `1-rc` is before `1`.
    fn against_end(&self) -> Ordering {
        match self {
            Self::Number(number) if !number.digits.is_empty() => Ordering::Greater,
            Self::Qualifier(qualifier) => qualifier.cmp(&Qualifier::Known(RELEASE)),
            Self::Number(_) | Self::Sublist => Ordering::Equal,
        }
    }

    fn is_null(&self) -> bool {
        self.against_end() == Ordering::Equal
    }
}

impl Version {
    /// None for a text that does not start with a digit (`latest`, `${revision}`), which Maven would
    /// order too, and for one that is not ASCII.
    pub fn parse(text: &str) -> Option<Self> {
        if !text.is_ascii() || !text.starts_with(|first: char| first.is_ascii_digit()) {
            return None;
        }
        let text = text.to_ascii_lowercase();
        let mut lists: Vec<Vec<Item>> = Vec::new();
        let mut list: Vec<Item> = Vec::new();
        let (mut is_digit, mut start) = (false, 0);
        for (at, character) in text.char_indices() {
            let pending = text.get(start..at).unwrap_or_default();
            match character {
                '.' | '-' => {
                    list.push(if pending.is_empty() {
                        Item::new("0", true)
                    } else {
                        Item::new(pending, is_digit)
                    });
                    start = at + 1;
                    if character == '-' {
                        lists.push(std::mem::take(&mut list));
                    }
                }
                '0'..='9' => {
                    if !is_digit && !pending.is_empty() {
                        if !list.is_empty() {
                            lists.push(std::mem::take(&mut list));
                        }
                        lists.push(vec![Item::Qualifier(Qualifier::new(pending, true))]);
                        start = at;
                    }
                    is_digit = true;
                }
                _ => {
                    if is_digit && !pending.is_empty() {
                        list.push(Item::new(pending, true));
                        lists.push(std::mem::take(&mut list));
                        start = at;
                    }
                    is_digit = false;
                }
            }
        }
        let last = text.get(start..).unwrap_or_default();
        if !last.is_empty() {
            if !is_digit && !list.is_empty() {
                lists.push(std::mem::take(&mut list));
            }
            list.push(Item::new(last, is_digit));
        }
        lists.push(list);
        Some(Self::normalised(lists))
    }

    /// Each list without its null items at the end, and no empty sublist at the end.
    fn normalised(mut lists: Vec<Vec<Item>>) -> Self {
        for list in &mut lists {
            while list.last().is_some_and(Item::is_null) {
                list.pop();
            }
        }
        while lists.last().is_some_and(Vec::is_empty) {
            lists.pop();
        }
        let mut items = Vec::new();
        for (depth, list) in lists.into_iter().enumerate() {
            if depth > 0 {
                items.push(Item::Sublist);
            }
            items.extend(list);
        }
        Self(items)
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        let (mut left, mut right) = (self.0.iter(), other.0.iter());
        loop {
            let order = match (left.next(), right.next()) {
                (None, None) => return Some(Ordering::Equal),
                (Some(item), None) => item.against_end(),
                (None, Some(item)) => item.against_end().reverse(),
                (Some(Item::Number(a)), Some(Item::Number(b))) => a.cmp(b),
                (Some(Item::Qualifier(a)), Some(Item::Qualifier(b))) => a.cmp(b),
                (Some(Item::Sublist), Some(Item::Sublist)) => Ordering::Equal,
                (Some(Item::Number(_)), _) | (_, Some(Item::Qualifier(_))) => Ordering::Greater,
                (Some(Item::Qualifier(_)), _) | (_, Some(Item::Number(_))) => Ordering::Less,
            };
            if order != Ordering::Equal {
                return Some(order);
            }
        }
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.partial_cmp(other) == Some(Ordering::Equal)
    }
}

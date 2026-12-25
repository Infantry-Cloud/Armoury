//! The field types of a vendor's document: each refuses what its format, or the store, does not take.

use std::{fmt, marker::PhantomData};

use jiff::Timestamp;
use serde::{
    Deserialize, Deserializer,
    de::{Error, MapAccess, Visitor, value::MapAccessDeserializer},
};

/// A text without NUL, which Postgres refuses.
#[derive(Clone, Debug)]
pub struct Text(pub String);

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let text = String::deserialize(from)?;
        if text.contains('\0') {
            return Err(D::Error::custom(
                "it has a character that cannot be stored (NUL)",
            ));
        }
        Ok(Self(text))
    }
}

/// A text of at most `MAX` characters; it can be empty.
#[derive(Clone, Debug)]
pub struct Short<const MAX: usize>(pub String);

impl<'de, const MAX: usize> Deserialize<'de> for Short<MAX> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let Text(text) = Text::deserialize(from)?;
        if text.chars().count() > MAX {
            return Err(D::Error::custom(format!(
                "it has more than {MAX} characters"
            )));
        }
        Ok(Self(text))
    }
}

/// An identifier: a `Short` text that is not blank, without the spaces around it.
#[derive(Clone, Debug)]
pub struct Id<const MAX: usize>(pub String);

impl<'de, const MAX: usize> Deserialize<'de> for Id<MAX> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let Short(text) = Short::<MAX>::deserialize(from)?;
        let text = text.trim();
        if text.is_empty() {
            return Err(D::Error::custom("it is empty"));
        }
        Ok(Self(text.to_owned()))
    }
}

/// A time with its offset (RFC 3339), from the year 0 on.
#[derive(Clone, Copy, Debug)]
pub struct Time(pub Timestamp);

impl<'de> Deserialize<'de> for Time {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let text = String::deserialize(from)?;
        text.parse()
            .ok()
            .filter(|_| text.starts_with(|first: char| first.is_ascii_digit()))
            .map(Self)
            .ok_or_else(|| D::Error::custom("it is not a time like 2026-12-25T09:00:00Z"))
    }
}

/// A `T` from a JSON object only: serde also reads a struct from an array, which no format allows.
#[derive(Clone, Debug)]
pub struct Object<T>(pub T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Fields<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for Fields<T> {
            type Value = Object<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        from.deserialize_map(Fields(PhantomData))
    }
}

/// For an optional field: it can be absent, and null is not a value of either format.
pub fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    from: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(from).map(Some)
}

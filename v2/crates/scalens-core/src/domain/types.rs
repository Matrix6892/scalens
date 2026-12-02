use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::{fmt, marker::PhantomData, ops::Deref, str::FromStr};

/// Digests from distinct sources cannot be exchanged.
/// ```compile_fail
/// use scalens_core::domain::types::{InputDigest, PacketDigest};
/// fn bind(_: PacketDigest) {}
/// fn wrong(input: InputDigest) { bind(input); }
/// ```
/// ```compile_fail
/// use scalens_core::domain::types::InputDigest;
/// let _ = InputDigest::hash(b"input").0;
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String", bound(serialize = "Tag: Clone", deserialize = ""))]
pub struct Digest<Tag>(String, PhantomData<Tag>);

macro_rules! digest_tags {
    ($($alias:ident => $tag:ident),+ $(,)?) => {$(
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum $tag {}
        pub type $alias = Digest<$tag>;
    )+};
}

digest_tags! {
    InputDigest => Input,
    PacketDigest => Packet,
    ReceiptDigest => Receipt,
    ToolDigest => ToolBinary,
    LogDigest => Log,
    ProfileDigest => Profile,
    ContractDigest => Contract,
}

impl<Tag> Digest<Tag> {
    pub fn hash(bytes: &[u8]) -> Self {
        Self(format!("{:x}", Sha256::digest(bytes)), PhantomData)
    }
}

impl<Tag> FromStr for Digest<Tag> {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, String> {
        if value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()) {
            Ok(Self(value.to_ascii_lowercase(), PhantomData))
        } else {
            Err("expected a 64-character hex SHA-256".into())
        }
    }
}

impl<Tag> TryFrom<String> for Digest<Tag> {
    type Error = String;
    fn try_from(value: String) -> Result<Self, String> {
        value.parse()
    }
}

impl<Tag> From<Digest<Tag>> for String {
    fn from(value: Digest<Tag>) -> Self {
        value.0
    }
}

/// ```compile_fail
/// use scalens_core::domain::types::AttemptId;
/// let _ = AttemptId("..".into());
/// ```
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AttemptId(String);

impl FromStr for AttemptId {
    type Err = String;

    fn from_str(id: &str) -> Result<Self, String> {
        if (1..=128).contains(&id.len())
            && !matches!(id, "." | "..")
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
        {
            Ok(Self(id.into()))
        } else {
            Err("invalid attempt_id".into())
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct NonEmpty(String);

impl TryFrom<String> for NonEmpty {
    type Error = String;
    fn try_from(value: String) -> Result<Self, String> {
        let text = value.trim();
        if text.is_empty() { Err("expected non-empty text".into()) } else { Ok(Self(text.into())) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct EventOutcome(String);

impl TryFrom<String> for EventOutcome {
    type Error = String;
    fn try_from(value: String) -> Result<Self, String> {
        if value.trim().is_empty() { Err("empty outcome".into()) } else { Ok(Self(value)) }
    }
}

macro_rules! string_access {
    ($($name:ident $(<$tag:ident>)?),+ $(,)?) => {$(
        impl$(<$tag>)? $name$(<$tag>)? {
            pub fn as_str(&self) -> &str { &self.0 }
        }
        impl$(<$tag>)? Deref for $name$(<$tag>)? {
            type Target = str;
            fn deref(&self) -> &str { self.as_str() }
        }
        impl$(<$tag>)? fmt::Display for $name$(<$tag>)? {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.as_str()) }
        }
    )+};
}

string_access!(Digest<Tag>, AttemptId, NonEmpty, EventOutcome);

impl TryFrom<String> for AttemptId {
    type Error = String;
    fn try_from(value: String) -> Result<Self, String> {
        value.parse()
    }
}

macro_rules! into_string {
    ($($name:ident),+) => {$(
        impl From<$name> for String {
            fn from(value: $name) -> Self { value.0 }
        }
    )+};
}
into_string!(AttemptId, NonEmpty, EventOutcome);

macro_rules! finite {
    ($name:ident, $op:tt, $description:literal) => {
        #[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
        #[serde(try_from = "f64", into = "f64")]
        pub struct $name(f64);
        impl TryFrom<f64> for $name {
            type Error = String;
            fn try_from(value: f64) -> Result<Self, String> {
                if value.is_finite() && value $op 0. { Ok(Self(value)) } else { Err($description.into()) }
            }
        }
        impl From<$name> for f64 {
            fn from(value: $name) -> Self { value.0 }
        }
    };
}
finite!(PositiveFinite, >, "baseline must be finite and positive");
finite!(NonNegativeFinite, >=, "expected finite non-negative number");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Millis(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutcomeClass {
    Verified,
    FalsifiedHonest,
    Blocked,
    Crashed,
    Rework,
    Failed,
    Completed,
    Retired,
    Stale,
    Other,
}

impl EventOutcome {
    pub fn class(&self) -> OutcomeClass {
        use OutcomeClass::*;
        for (prefix, class) in [
            ("verified", Verified),
            ("falsified_honest", FalsifiedHonest),
            ("blocked", Blocked),
            ("crashed", Crashed),
            ("rework", Rework),
            ("failed", Failed),
            ("completed", Completed),
            ("retired", Retired),
            ("stale", Stale),
        ] {
            if self.strip_prefix(prefix).is_some_and(|rest| rest.is_empty() || rest.starts_with('_')) {
                return class;
            }
        }
        Other
    }
}

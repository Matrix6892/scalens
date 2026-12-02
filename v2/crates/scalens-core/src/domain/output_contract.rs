use super::types::{ContractDigest, LogDigest};
use serde::{Deserialize, Deserializer, Serialize, de};
use serde_json::{Map, Value};
use std::{collections::BTreeSet, fmt};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RawOutputContract {
    #[serde(default)]
    id: Option<String>,
    min_items: u64,
    pointer: String,
    #[serde(default)]
    required_pointers: Vec<String>,
    version: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct OutputContract(RawOutputContract);

impl<'de> Deserialize<'de> for OutputContract {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let UniqueJson(doc) = UniqueJson::deserialize(deserializer)?;
        if !doc.is_object() {
            return Err(de::Error::custom("output contract must be a JSON object"));
        }
        let raw: RawOutputContract = serde_json::from_value(doc).map_err(de::Error::custom)?;
        Self::try_from(raw).map_err(de::Error::custom)
    }
}

/// Sealed validated contract paired immutably with its canonical SHA-256 digest.
///
/// ```compile_fail
/// use scalens_core::domain::{output_contract::{CompiledOutputContract, OutputContract}, types::ContractDigest};
/// fn forge(contract: OutputContract, sha256: ContractDigest) -> CompiledOutputContract {
///     CompiledOutputContract { contract, sha256 }
/// }
/// ```
#[derive(Clone, Debug)]
pub struct CompiledOutputContract {
    contract: OutputContract,
    sha256: ContractDigest,
}

impl CompiledOutputContract {
    pub fn digest(&self) -> &str {
        self.sha256.as_str()
    }
}

fn valid_pointer(ptr: &str) -> bool {
    (ptr.is_empty() || ptr.starts_with('/'))
        && ptr
            .split('~')
            .skip(1)
            .all(|part| part.starts_with(['0', '1']))
}

impl TryFrom<RawOutputContract> for OutputContract {
    type Error = String;
    fn try_from(raw: RawOutputContract) -> Result<Self, String> {
        if raw.version != 1 {
            return Err("output contract version must be 1".into());
        }
        if raw.id.as_ref().is_some_and(|id| {
            id.trim().is_empty() || id.len() > 128 || id.chars().any(char::is_control)
        }) {
            return Err("output contract id must be non-blank, at most 128 bytes, and free of control characters".into());
        }
        if !valid_pointer(&raw.pointer) {
            return Err("invalid output contract pointer".into());
        }
        let mut seen = BTreeSet::new();
        for pointer in &raw.required_pointers {
            if !valid_pointer(pointer) {
                return Err(format!("invalid required pointer {pointer:?}"));
            }
            if !seen.insert(pointer) {
                return Err(format!("duplicate required pointer {pointer:?}"));
            }
        }
        Ok(Self(raw))
    }
}

impl OutputContract {
    pub fn compile(self) -> Result<CompiledOutputContract, String> {
        let canonical = serde_json::to_vec(&self).map_err(|err| err.to_string())?;
        Ok(CompiledOutputContract { contract: self, sha256: ContractDigest::hash(&canonical) })
    }
}

// fplint: allow(pure-untyped-container): Strict duplicate-key JSON tree parser for RFC 6901 pointer evaluation.
pub(crate) struct UniqueJson(pub Value);

impl<'de> Deserialize<'de> for UniqueJson {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct UniqueVisitor;
        impl<'de> de::Visitor<'de> for UniqueVisitor {
            type Value = UniqueJson;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("any JSON value with unique object keys")
            }
            fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E> { Ok(UniqueJson(Value::Bool(v))) }
            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> { Ok(UniqueJson(Value::from(v))) }
            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> { Ok(UniqueJson(Value::from(v))) }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Self::Value, E> {
                serde_json::Number::from_f64(v)
                    .map(|n| UniqueJson(Value::Number(n)))
                    .ok_or_else(|| E::custom("non-finite JSON number"))
            }
            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> { Ok(UniqueJson(Value::String(v.into()))) }
            fn visit_string<E>(self, v: String) -> Result<Self::Value, E> { Ok(UniqueJson(Value::String(v))) }
            fn visit_unit<E>(self) -> Result<Self::Value, E> { Ok(UniqueJson(Value::Null)) }
            fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element::<UniqueJson>()? {
                    items.push(item.0);
                }
                Ok(UniqueJson(Value::Array(items)))
            }
            fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                // fplint: allow(pure-untyped-container): Strict duplicate-key JSON object visitor for RFC 6901 pointer evaluation.
                let mut fields = Map::new();
                while let Some((key, value)) = map.next_entry::<String, UniqueJson>()? {
                    if fields.insert(key.clone(), value.0).is_some() {
                        return Err(de::Error::custom(format!("duplicate JSON key {key:?}")));
                    }
                }
                Ok(UniqueJson(Value::Object(fields)))
            }
        }
        deserializer.deserialize_any(UniqueVisitor)
    }
}

pub fn parse_contract(bytes: &[u8]) -> Result<CompiledOutputContract, String> {
    let contract: OutputContract = serde_json::from_slice(bytes).map_err(|err| err.to_string())?;
    contract.compile()
}

/// Sealed qualification verdict produced only by [`qualify`].
///
/// ```compile_fail
/// use scalens_core::domain::output_contract::{parse_contract, qualify};
/// let contract = parse_contract(br#"{"version":1,"pointer":"/items","min_items":1}"#).unwrap();
/// let mut verdict = qualify(&contract, br#"{"items":[]}"#);
/// verdict.passed = true;
/// ```
#[derive(Debug, Serialize)]
pub struct QualificationVerdict {
    version: u32,
    kind: &'static str,
    passed: bool,
    contract_id: Option<String>,
    contract_sha256: String,
    sample_sha256: String,
    pointer: String,
    min_items: u64,
    item_count: Option<u64>,
    failure_class: Option<&'static str>,
    reason: Option<&'static str>,
    failed_pointer: Option<String>,
}

impl QualificationVerdict {
    pub fn passed(&self) -> bool {
        self.passed
    }

    pub fn contract_sha256(&self) -> &str {
        &self.contract_sha256
    }

    fn fail(self, reason: &'static str) -> Self {
        Self { passed: false, failure_class: Some("FC-4"), reason: Some(reason), ..self }
    }
}

// fplint: allow(pure-untyped-container): Required pointers can select any JSON type.
fn non_empty(value: &Value) -> bool {
    if let Some(text) = value.as_str() { return !text.trim().is_empty(); }
    if let Some(items) = value.as_array() { return !items.is_empty(); }
    if let Some(fields) = value.as_object() { return !fields.is_empty(); }
    if let Some(number) = value.as_number() { return number.as_f64().is_none_or(f64::is_finite); }
    value.is_boolean()
}

pub fn qualify(compiled: &CompiledOutputContract, sample_bytes: &[u8]) -> QualificationVerdict {
    let contract = &compiled.contract.0;
    let mut verdict = QualificationVerdict {
        version: 1,
        kind: "qualify_output",
        passed: true,
        contract_id: contract.id.clone(),
        contract_sha256: compiled.digest().into(),
        sample_sha256: LogDigest::hash(sample_bytes).into(),
        pointer: contract.pointer.clone(),
        min_items: contract.min_items,
        item_count: None,
        failure_class: None,
        reason: None,
        failed_pointer: None,
    };
    if sample_bytes.iter().all(u8::is_ascii_whitespace) {
        return verdict.fail("empty_sample");
    }
    let Ok(UniqueJson(doc)) = serde_json::from_slice(sample_bytes) else {
        return verdict.fail("invalid_json");
    };
    let Some(value) = doc.pointer(&contract.pointer) else {
        return verdict.fail("missing_pointer");
    };
    let Some(items) = value.as_array() else {
        return verdict.fail("wrong_type");
    };
    let count = u64::try_from(items.len()).unwrap_or(u64::MAX);
    verdict.item_count = Some(count);
    if count < contract.min_items {
        return verdict.fail("too_few_items");
    }
    for pointer in &contract.required_pointers {
        if !doc.pointer(pointer).is_some_and(non_empty) {
            verdict.failed_pointer = Some(pointer.clone());
            return verdict.fail("missing_required_pointer");
        }
    }
    verdict
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_deserialization_rejects_invalid_version_tuples_and_duplicate_keys() {
        for raw in [
            r#"{"version":2,"pointer":"/items","min_items":1}"#,
            r#"[null,1,"/items",[],1]"#,
            r#"{"version":1,"pointer":"/items","min_items":1,"min_items":0}"#,
            r#"{"version":1,"pointer":"items","min_items":1}"#,
            r#"{"version":1,"pointer":"/items","min_items":1,"required_pointers":["/a","/a"]}"#,
        ] {
            assert!(serde_json::from_str::<OutputContract>(raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn compiled_contract_binds_verdict_digest_and_rejects_duplicate_sample_keys() {
        let strict = parse_contract(br#"{"version":1,"pointer":"/items","min_items":1}"#).unwrap();
        let permissive =
            parse_contract(br#"{"version":1,"pointer":"/items","min_items":0}"#).unwrap();
        assert_ne!(strict.digest(), permissive.digest());
        let ok = qualify(&permissive, br#"{"items":[]}"#);
        assert!(ok.passed);
        assert_eq!(ok.contract_sha256, permissive.digest());
        for dup in [
            br#"{"items":[],"items":[1]}"#.as_slice(),
            br#"{"items":[{"a":1,"\u0061":2}]}"#.as_slice(),
        ] {
            let bad = qualify(&strict, dup);
            assert!(!bad.passed);
            assert_eq!(bad.failure_class, Some("FC-4"));
            assert_eq!(bad.reason, Some("invalid_json"));
        }
    }
}

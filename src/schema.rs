use std::{
    any::{TypeId, type_name},
    collections::HashMap,
    sync::{LazyLock, RwLock},
};

use jsonschema::Validator;
use schemars::{JsonSchema, Schema, generate::SchemaSettings};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use super::problem::{FieldError, Problem};

static CONTRACTS: LazyLock<RwLock<HashMap<TypeId, &'static Contract>>> =
    LazyLock::new(Default::default);

/// The schema of a request type and its compiled validator
pub(super) struct Contract {
    schema: Value,
    validator: Validator,
}

impl Contract {
    /// Compiled once for each type and kept until the process exits
    pub fn of<T: JsonSchema + 'static>() -> &'static Self {
        let id = TypeId::of::<T>();
        if let Some(contract) = CONTRACTS.read().expect("contracts lock").get(&id) {
            return contract;
        }

        let mut schema = inline::<T>().to_value();
        add_integer_bounds(&mut schema);
        let validator = jsonschema::draft202012::options()
            .should_validate_formats(true)
            .build(&schema)
            .unwrap_or_else(|err| panic!("invalid schema for {}: {err}", type_name::<T>()));

        let mut contracts = CONTRACTS.write().expect("contracts lock");
        contracts
            .entry(id)
            .or_insert_with(|| Box::leak(Box::new(Self { schema, validator })))
    }

    /// Validates `value` and reports every problem at once, not only the first
    pub fn parse<T: DeserializeOwned>(&self, root: &str, value: Value) -> Result<T, Problem> {
        let errors: Vec<_> = self
            .validator
            .iter_errors(&value)
            .map(|err| FieldError {
                location: format!(
                    "{root}{}",
                    err.instance_path().to_string().replace('/', ".")
                ),
                // Masked, so a rejected password is not repeated in the response
                message: err.masked().to_string(),
            })
            .collect();
        if !errors.is_empty() {
            return Err(Problem::validation(errors));
        }

        // Only reachable when serde is stricter than the schema
        serde_json::from_value(value).map_err(|err| {
            tracing::debug!("{root} passed validation but not deserialization: {err}");
            Problem::validation(vec![FieldError {
                location: root.to_string(),
                message: "value does not have the expected format".to_string(),
            }])
        })
    }

    /// Query and path values arrive as text. Converts them to the types the
    /// schema asks for, then validates them like a body.
    pub fn parse_params<T: DeserializeOwned>(
        &self,
        root: &str,
        pairs: Vec<(String, String)>,
    ) -> Result<T, Problem> {
        let mut grouped: HashMap<String, Vec<String>> = HashMap::new();
        for (name, value) in pairs {
            grouped.entry(name).or_default().push(value);
        }

        let object: Map<_, _> = grouped
            .into_iter()
            .map(|(name, values)| {
                let schema = &self.schema["properties"][&name];
                let value = if accepts(schema, "array") {
                    values
                        .iter()
                        .map(|v| from_text(v, &schema["items"]))
                        .collect()
                } else if let [value] = values.as_slice() {
                    from_text(value, schema)
                } else {
                    // Sent twice but not a list: left for validation to reject
                    json!(values)
                };
                (name, value)
            })
            .collect();
        self.parse(root, Value::Object(object))
    }
}

/// The schema of `T` with nested types written in place instead of referenced
pub(super) fn inline<T: JsonSchema>() -> Schema {
    SchemaSettings::draft2020_12()
        .with(|s| s.inline_subschemas = true)
        .into_generator()
        .into_root_schema_for::<T>()
}

/// Text that doesn't fit is left as text, so validation reports the wrong type
fn from_text(text: &str, schema: &Value) -> Value {
    if accepts(schema, "integer") {
        if let Ok(n) = text.parse::<i64>() {
            return json!(n);
        }
        if let Ok(n) = text.parse::<u64>() {
            return json!(n);
        }
    }
    if accepts(schema, "number")
        && let Ok(n) = text.parse::<f64>()
        && n.is_finite()
    {
        return json!(n);
    }
    if accepts(schema, "boolean")
        && let Ok(b) = text.parse::<bool>()
    {
        return json!(b);
    }
    json!(text)
}

fn accepts(schema: &Value, kind: &str) -> bool {
    match &schema["type"] {
        Value::String(t) => t == kind,
        Value::Array(types) => types.iter().any(|t| t == kind),
        _ => ["anyOf", "oneOf"]
            .iter()
            .filter_map(|key| schema[key].as_array())
            .flatten()
            .any(|option| accepts(option, kind)),
    }
}

/// `format: int32` is only a hint in JSON Schema, so spell out the range.
/// Otherwise a number that is too big fails later, with a vague message.
fn add_integer_bounds(schema: &mut Value) {
    match schema {
        Value::Object(map) => {
            let bounds = match map.get("format").and_then(Value::as_str) {
                Some("int8") => Some((i8::MIN.into(), i8::MAX.into())),
                Some("int16") => Some((i16::MIN.into(), i16::MAX.into())),
                Some("int32") => Some((i32::MIN.into(), i32::MAX.into())),
                Some("uint8") => Some((0, u8::MAX.into())),
                Some("uint16") => Some((0, u16::MAX.into())),
                Some("uint32") => Some((0_i64, i64::from(u32::MAX))),
                _ => None,
            };
            if let Some((min, max)) = bounds {
                map.entry("minimum").or_insert(json!(min));
                map.entry("maximum").or_insert(json!(max));
            }
            map.values_mut().for_each(add_integer_bounds);
        }
        Value::Array(items) => items.iter_mut().for_each(add_integer_bounds),
        _ => {}
    }
}

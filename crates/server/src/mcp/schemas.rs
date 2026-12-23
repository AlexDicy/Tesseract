//! The descriptions of the tools use only what every app and model understands.

use rmcp::model::JsonObject;
use serde_json::Value;

/// Whatever may be null may also be left out, and not every model accepts a list of types.
pub fn remove_null(schema: &mut JsonObject) {
    if let Some(Value::Array(types)) = schema.get_mut("type") {
        types.retain(|kind| kind != "null");
        if let [only] = &mut types[..] {
            schema["type"] = only.take();
        }
    }
    if schema.get("default").is_some_and(Value::is_null) {
        schema.remove("default");
    }
    each_part(schema, remove_null);
}

/// Those of numbers are not part of the standard.
pub fn remove_formats(schema: &mut JsonObject) {
    if schema.get("format").is_some_and(Value::is_string) {
        schema.remove("format");
    }
    each_part(schema, remove_formats);
}

fn each_part(schema: &mut JsonObject, change: fn(&mut JsonObject)) {
    for part in schema.values_mut() {
        match part {
            Value::Object(part) => change(part),
            Value::Array(parts) => {
                parts.iter_mut().filter_map(Value::as_object_mut).for_each(change);
            }
            _ => {}
        }
    }
}

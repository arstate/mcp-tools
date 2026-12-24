pub mod mutate;
pub mod pages;
pub mod read;

use serde_json::{json, Value};

use crate::util::{truncate_chars, MAX_RESULT_CHARS};

pub fn text_content(s: &str) -> Value {
    json!([{
        "type": "text",
        "text": truncate_chars(s, MAX_RESULT_CHARS),
    }])
}

pub fn json_content(v: &Value, compact: bool) -> Value {
    let raw = if compact {
        serde_json::to_string(v).unwrap_or_else(|_| "null".to_string())
    } else {
        serde_json::to_string_pretty(v).unwrap_or_else(|_| "null".to_string())
    };
    text_content(&raw)
}

pub fn image_content(data: &str, mime_type: &str) -> Value {
    json!({
        "type": "image",
        "data": data,
        "mimeType": mime_type,
    })
}

pub fn require_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("missing or empty required string argument: {key}"))
}

pub fn opt_str<'a>(args: &'a Value, key: &str) -> Result<Option<&'a str>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(format!("argument '{key}' must be a string")),
    }
}

pub fn opt_bool(args: &Value, key: &str) -> Result<Option<bool>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(format!("argument '{key}' must be a boolean")),
    }
}

pub fn opt_f64(args: &Value, key: &str) -> Result<Option<f64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => {
            let f = n
                .as_f64()
                .ok_or_else(|| format!("argument '{key}' must be a finite number"))?;
            if !f.is_finite() {
                return Err(format!("argument '{key}' must be a finite number"));
            }
            Ok(Some(f))
        }
        Some(_) => Err(format!("argument '{key}' must be a number")),
    }
}

pub fn opt_pos_f64(args: &Value, key: &str) -> Result<Option<f64>, String> {
    match opt_f64(args, key)? {
        Some(v) if v <= 0.0 => Err(format!("argument '{key}' must be > 0")),
        other => Ok(other),
    }
}

pub fn opt_min_f64(args: &Value, key: &str, min: f64) -> Result<Option<f64>, String> {
    match opt_f64(args, key)? {
        Some(v) if v < min => Err(format!("argument '{key}' must be >= {min}")),
        other => Ok(other),
    }
}

pub fn opt_i64_range(
    args: &Value,
    key: &str,
    min: Option<i64>,
    max: Option<i64>,
) -> Result<Option<i64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => {
            let v = if let Some(i) = n.as_i64() {
                i
            } else if let Some(f) = n.as_f64() {
                if f.is_finite() && f.fract() == 0.0 && f >= i64::MIN as f64 && f <= i64::MAX as f64
                {
                    f as i64
                } else {
                    return Err(format!("argument '{key}' must be an integer"));
                }
            } else {
                return Err(format!("argument '{key}' must be an integer"));
            };
            if let Some(lo) = min {
                if v < lo {
                    return Err(format!("argument '{key}' must be >= {lo}"));
                }
            }
            if let Some(hi) = max {
                if v > hi {
                    return Err(format!("argument '{key}' must be <= {hi}"));
                }
            }
            Ok(Some(v))
        }
        Some(_) => Err(format!("argument '{key}' must be an integer")),
    }
}

pub fn opt_enum<'a>(args: &'a Value, key: &str, allowed: &[&str]) -> Result<Option<&'a str>, String> {
    match opt_str(args, key)? {
        None => Ok(None),
        Some(s) if allowed.contains(&s) => Ok(Some(s)),
        Some(s) => Err(format!(
            "invalid value '{s}' for '{key}'; expected one of: {}",
            allowed.join(", ")
        )),
    }
}

pub fn opt_font_name(args: &Value, key: &str) -> Result<Option<Value>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(map)) => {
            let family = map
                .get("family")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("'{key}.family' must be a string"))?;
            let style = map
                .get("style")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("'{key}.style' must be a string"))?;
            Ok(Some(json!({ "family": family, "style": style })))
        }
        Some(_) => Err(format!("argument '{key}' must be an object {{family, style}}")),
    }
}

pub fn opt_array<'a>(args: &'a Value, key: &str) -> Result<Option<&'a Vec<Value>>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(arr)) => Ok(Some(arr)),
        Some(_) => Err(format!("argument '{key}' must be an array")),
    }
}

pub fn require_array<'a>(args: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    args.get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("missing required array argument: {key}"))
}

pub fn require_str_array(args: &Value, key: &str) -> Result<Vec<String>, String> {
    let arr = require_array(args, key)?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        match item.as_str() {
            Some(s) => out.push(s.to_string()),
            None => return Err(format!("all entries in '{key}' must be strings")),
        }
    }
    Ok(out)
}

pub fn insert_opt(map: &mut serde_json::Map<String, Value>, key: &str, val: Option<Value>) {
    if let Some(v) = val {
        map.insert(key.to_string(), v);
    }
}

pub fn read_only_ann() -> Value {
    json!({ "readOnlyHint": true })
}

pub fn destructive_ann() -> Value {
    json!({ "destructiveHint": true })
}

pub fn tool_spec(
    name: &str,
    description: &str,
    input_schema: Value,
    annotations: Option<Value>,
) -> Value {
    let mut obj = serde_json::Map::new();
    obj.insert("name".to_string(), json!(name));
    obj.insert("description".to_string(), json!(description));
    obj.insert("inputSchema".to_string(), input_schema);
    if let Some(ann) = annotations {
        obj.insert("annotations".to_string(), ann);
    }
    Value::Object(obj)
}

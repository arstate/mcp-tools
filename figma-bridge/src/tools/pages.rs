use serde_json::{json, Value};

use crate::relay_client::RelayClient;
use crate::tools::{
    destructive_ann, json_content, opt_str, require_array, require_str, tool_spec,
};
use crate::util::js_literal;

pub fn specs() -> Vec<Value> {
    vec![
        tool_spec(
            "create_page",
            "Create a new page in the file. Returns the new page's id and name. Use get_basic_info to list existing pages.",
            json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Display name; defaults to \"Page N\"" }
                }
            }),
            Some(destructive_ann()),
        ),
        tool_spec(
            "rename_pages",
            "Rename one or more pages in a single call. Does not switch which page the user is viewing.",
            json!({
                "type": "object",
                "properties": {
                    "updates": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "page_id": { "type": "string" },
                                "name": { "type": "string" }
                            },
                            "required": ["page_id", "name"]
                        }
                    }
                },
                "required": ["updates"]
            }),
            Some(destructive_ann()),
        ),
    ]
}

pub async fn run(
    name: &str,
    args: &Value,
    relay: &RelayClient,
    compact: bool,
) -> Option<Result<Value, String>> {
    let res = match name {
        "create_page" => create_page(args, relay, compact).await,
        "rename_pages" => rename_pages(args, relay, compact).await,
        _ => return None,
    };
    Some(res)
}

async fn create_page(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let page_name = opt_str(args, "name")?;
    let assign = match page_name {
        Some(n) if !n.is_empty() => format!("p.name = {};", js_literal(n)?),
        _ => String::new(),
    };
    let code = format!(
        "return (async () => {{\n  const p = figma.createPage();\n  {assign}\n  return {{ id: p.id, name: p.name }};\n}})()"
    );
    let val = relay.exec(&code).await?;
    Ok(json_content(&val, compact))
}

async fn rename_pages(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let updates = require_array(args, "updates")?;
    let mut mapped = Vec::with_capacity(updates.len());
    for u in updates {
        let obj = u
            .as_object()
            .ok_or_else(|| "each entry in 'updates' must be an object".to_string())?;
        let val = Value::Object(obj.clone());
        let id = require_str(&val, "page_id")?;
        let new_name = require_str(&val, "name")?;
        mapped.push(json!({ "id": id, "name": new_name }));
    }
    let updates_json = js_literal(&mapped)?;
    let code = format!(
        "return (async () => {{\n  const out = [];\n  for (const u of {updates_json}) {{\n    const p = await figma.getNodeByIdAsync(u.id);\n    if (!p || p.type !== \"PAGE\") {{ out.push({{ id: u.id, error: \"not a page\" }}); continue; }}\n    p.name = u.name;\n    out.push({{ id: u.id, name: p.name }});\n  }}\n  return out;\n}})()"
    );
    let val = relay.exec(&code).await?;
    Ok(json_content(&val, compact))
}

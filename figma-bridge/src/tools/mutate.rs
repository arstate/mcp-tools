use std::io::Read;
use std::path::{Component, Path, Prefix};
use std::sync::OnceLock;
use std::time::Duration;

use base64::Engine;
use serde_json::{json, Map, Value};
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::DefaultConnector;
use url::Url;

use crate::relay_client::RelayClient;
use crate::tools::{
    destructive_ann, insert_opt, json_content, opt_array, opt_enum, opt_f64, opt_font_name,
    opt_min_f64, opt_pos_f64, opt_str, require_array, require_str, require_str_array,
    text_content, tool_spec,
};
use crate::util::{
    clean_base64_input, is_blocked_ip, is_private_host, js_literal, normalize_hex,
    MAX_IMAGE_BYTES, MAX_SVG_BYTES,
};

#[derive(Debug)]
struct SafeDnsResolver {
    inner: DefaultResolver,
}

impl Resolver for SafeDnsResolver {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: ureq::unversioned::transport::NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let host = uri.host().ok_or(ureq::Error::HostNotFound)?;
        if is_private_host(host) {
            return Err(ureq::Error::Other(Box::new(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                format!("blocked private/local host: {host}"),
            ))));
        }
        let addrs = self.inner.resolve(uri, config, timeout)?;
        let mut safe = self.empty();
        for addr in &addrs {
            if is_blocked_ip(addr.ip()) {
                return Err(ureq::Error::Other(Box::new(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    format!("blocked private/local resolved IP for {host}: {}", addr.ip()),
                ))));
            }
            safe.push(*addr);
        }
        if safe.is_empty() {
            return Err(ureq::Error::HostNotFound);
        }
        Ok(safe)
    }
}

fn image_http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .max_redirects(0)
            .http_status_as_error(false)
            .build();
        ureq::Agent::with_parts(
            config,
            DefaultConnector::default(),
            SafeDnsResolver {
                inner: DefaultResolver::default(),
            },
        )
    })
}

pub fn specs() -> Vec<Value> {
    vec![
        tool_spec(
            "notify",
            "Show a toast inside Figma (figma.notify) so the human sees what the agent did.",
            json!({
                "type": "object",
                "properties": { "message": { "type": "string" } },
                "required": ["message"]
            }),
            None,
        ),
        tool_spec(
            "create_frame",
            "Create a frame. Parent defaults to the current page. Pass layout_mode (HORIZONTAL/VERTICAL/NONE) plus item_spacing and padding_* for auto-layout.",
            json!({
                "type": "object",
                "properties": {
                    "parent_id": { "type": "string" },
                    "name": { "type": "string" },
                    "x": { "type": "number" },
                    "y": { "type": "number" },
                    "width": { "type": "number", "minimum": 0.01 },
                    "height": { "type": "number", "minimum": 0.01 },
                    "fills": { "type": "array", "items": { "description": "Figma Paint object" } },
                    "corner_radius": { "type": "number" },
                    "layout_mode": { "type": "string", "enum": ["NONE", "HORIZONTAL", "VERTICAL"] },
                    "item_spacing": { "type": "number" },
                    "padding_left": { "type": "number" },
                    "padding_right": { "type": "number" },
                    "padding_top": { "type": "number" },
                    "padding_bottom": { "type": "number" },
                    "primary_axis_align_items": { "type": "string", "enum": ["MIN", "MAX", "CENTER", "SPACE_BETWEEN"] },
                    "counter_axis_align_items": { "type": "string", "enum": ["MIN", "MAX", "CENTER", "BASELINE"] }
                }
            }),
            None,
        ),
        tool_spec(
            "create_text",
            "Create a text node. font_name is {family, style} (default Inter Regular; auto-loaded by plugin).",
            json!({
                "type": "object",
                "properties": {
                    "parent_id": { "type": "string" },
                    "name": { "type": "string" },
                    "characters": { "type": "string" },
                    "font_name": {
                        "type": "object",
                        "properties": {
                            "family": { "type": "string" },
                            "style": { "type": "string" }
                        },
                        "required": ["family", "style"]
                    },
                    "font_size": { "type": "number" },
                    "fills": { "type": "array", "items": { "description": "Figma Paint object" } },
                    "text_align_horizontal": { "type": "string", "enum": ["LEFT", "CENTER", "RIGHT", "JUSTIFIED"] },
                    "text_auto_resize": { "type": "string", "enum": ["NONE", "WIDTH_AND_HEIGHT", "HEIGHT", "TRUNCATE"] },
                    "x": { "type": "number" },
                    "y": { "type": "number" },
                    "width": { "type": "number", "minimum": 0.01 },
                    "height": { "type": "number", "minimum": 0.01 }
                }
            }),
            None,
        ),
        tool_spec(
            "create_svg",
            "Create/import vector nodes directly from an SVG string or local SVG file path. Scales proportionally if width/height is passed.",
            json!({
                "type": "object",
                "properties": {
                    "svg_content": { "type": "string", "description": "Raw SVG XML text" },
                    "svg_path": { "type": "string", "description": "Absolute file path to an SVG file on disk" },
                    "parent_id": { "type": "string", "description": "Target frame or page ID" },
                    "name": { "type": "string", "description": "Node name in layer list" },
                    "x": { "type": "number", "description": "X position" },
                    "y": { "type": "number", "description": "Y position" },
                    "width": { "type": "number", "exclusiveMinimum": 0, "description": "Target width (proportional scale)" },
                    "height": { "type": "number", "exclusiveMinimum": 0, "description": "Target height (proportional scale)" },
                    "color": { "type": "string", "description": "Optional hex tint color (e.g. #012969) applied to vector fills" }
                }
            }),
            None,
        ),
        tool_spec(
            "update_text",
            "Safely update characters and styling of an existing text node with automatic multi-font preloading to prevent font errors.",
            json!({
                "type": "object",
                "properties": {
                    "node_id": { "type": "string", "description": "Text node ID to update" },
                    "characters": { "type": "string", "description": "New text content" },
                    "font_size": { "type": "number", "exclusiveMinimum": 0, "description": "Optional new font size in px" },
                    "font_name": {
                        "type": "object",
                        "properties": {
                            "family": { "type": "string" },
                            "style": { "type": "string" }
                        },
                        "required": ["family", "style"]
                    },
                    "color": { "type": "string", "description": "Optional new hex fill color (e.g. #012969)" },
                    "fills": { "type": "array", "items": { "description": "Figma Paint object" }, "description": "Optional new fill colors" }
                },
                "required": ["node_id", "characters"]
            }),
            None,
        ),
        tool_spec(
            "tidy_layout",
            "Tidy and align a frame: snap coordinates/dimensions to whole integer pixels (eliminating subpixel jitter) or apply clean Auto Layout with uniform spacing and padding.",
            json!({
                "type": "object",
                "properties": {
                    "node_id": { "type": "string", "description": "Frame node ID to tidy" },
                    "mode": { "type": "string", "enum": ["PIXEL_GRID", "AUTO_LAYOUT"], "default": "PIXEL_GRID" },
                    "layout_mode": { "type": "string", "enum": ["HORIZONTAL", "VERTICAL"] },
                    "item_spacing": { "type": "number" },
                    "padding": { "type": "number" },
                    "corner_radius": { "type": "number" },
                    "align_items": { "type": "string", "enum": ["MIN", "CENTER", "MAX", "SPACE_BETWEEN"] },
                    "counter_align_items": { "type": "string", "enum": ["MIN", "CENTER", "MAX"] }
                },
                "required": ["node_id"]
            }),
            None,
        ),
        tool_spec(
            "set_properties",
            "Set any writable Plugin API properties on a node in one call: {\"cornerRadius\": 8, \"opacity\": 0.5, ...}. Unknown keys throw the API's own error.",
            json!({
                "type": "object",
                "properties": {
                    "node_id": { "type": "string" },
                    "properties": {
                        "type": "object",
                        "additionalProperties": true,
                        "description": "key/value map of Plugin API properties"
                    }
                },
                "required": ["node_id", "properties"]
            }),
            None,
        ),
        tool_spec(
            "delete_node",
            "Remove a node from the document.",
            json!({
                "type": "object",
                "properties": { "node_id": { "type": "string" } },
                "required": ["node_id"]
            }),
            Some(destructive_ann()),
        ),
        tool_spec(
            "clone_node",
            "Duplicate a node, optionally into a different parent and position.",
            json!({
                "type": "object",
                "properties": {
                    "node_id": { "type": "string" },
                    "parent_id": { "type": "string" },
                    "x": { "type": "number" },
                    "y": { "type": "number" }
                },
                "required": ["node_id"]
            }),
            None,
        ),
        tool_spec(
            "set_fills",
            "Replace a node's fills with Figma Paint objects.",
            json!({
                "type": "object",
                "properties": {
                    "node_id": { "type": "string" },
                    "fills": { "type": "array", "items": { "description": "Figma Paint object" } }
                },
                "required": ["node_id", "fills"]
            }),
            None,
        ),
        tool_spec(
            "set_strokes",
            "Replace a node's strokes with Figma Paint objects, optionally setting stroke_weight.",
            json!({
                "type": "object",
                "properties": {
                    "node_id": { "type": "string" },
                    "strokes": { "type": "array", "items": { "description": "Figma Paint object" } },
                    "stroke_weight": { "type": "number", "minimum": 0 }
                },
                "required": ["node_id", "strokes"]
            }),
            None,
        ),
        tool_spec(
            "set_effects",
            "Replace a node's effects (shadows, blurs) with Figma Effect objects.",
            json!({
                "type": "object",
                "properties": {
                    "node_id": { "type": "string" },
                    "effects": { "type": "array", "items": {} }
                },
                "required": ["node_id", "effects"]
            }),
            None,
        ),
        tool_spec(
            "import_component",
            "Instantiate a team library component by its component key (from the component's share link or get_node on an instance).",
            json!({
                "type": "object",
                "properties": {
                    "component_key": { "type": "string" },
                    "parent_id": { "type": "string" },
                    "x": { "type": "number" },
                    "y": { "type": "number" }
                },
                "required": ["component_key"]
            }),
            None,
        ),
        tool_spec(
            "set_image_fill",
            "Set a node's fill to an image: pass image_url (fetched by the relay) or image_base64. This is how a placeholder rectangle becomes a real screenshot. scale_mode defaults to FILL.",
            json!({
                "type": "object",
                "properties": {
                    "node_id": { "type": "string" },
                    "image_url": { "type": "string", "description": "URL to fetch the image from" },
                    "image_base64": { "type": "string", "description": "Raw image bytes, base64" },
                    "scale_mode": { "type": "string", "enum": ["FILL", "FIT", "CROP", "TILE"] }
                },
                "required": ["node_id"]
            }),
            None,
        ),
        tool_spec(
            "set_selection",
            "Select nodes in the Figma editor and scroll the viewport to them, so the human sees where you are working.",
            json!({
                "type": "object",
                "properties": {
                    "node_ids": { "type": "array", "items": { "type": "string" } }
                },
                "required": ["node_ids"]
            }),
            None,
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
        "notify" => notify(args, relay).await,
        "create_frame" => create_frame(args, relay, compact).await,
        "create_text" => create_text(args, relay, compact).await,
        "create_svg" => create_svg(args, relay, compact).await,
        "update_text" => update_text(args, relay, compact).await,
        "tidy_layout" => tidy_layout(args, relay, compact).await,
        "set_properties" => set_properties(args, relay, compact).await,
        "delete_node" => delete_node(args, relay, compact).await,
        "clone_node" => clone_node(args, relay, compact).await,
        "set_fills" => set_fills(args, relay, compact).await,
        "set_strokes" => set_strokes(args, relay, compact).await,
        "set_effects" => set_effects(args, relay, compact).await,
        "import_component" => import_component(args, relay, compact).await,
        "set_image_fill" => set_image_fill(args, relay, compact).await,
        "set_selection" => set_selection(args, relay, compact).await,
        _ => return None,
    };
    Some(res)
}

async fn notify(args: &Value, relay: &RelayClient) -> Result<Value, String> {
    let message = require_str(args, "message")?;
    relay
        .call_plugin("notify", json!({ "message": message }))
        .await?;
    Ok(text_content("ok"))
}

async fn create_frame(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let mut p = Map::new();
    insert_opt(&mut p, "parentId", opt_str(args, "parent_id")?.map(|s| json!(s)));
    insert_opt(&mut p, "name", opt_str(args, "name")?.map(|s| json!(s)));
    insert_opt(&mut p, "x", opt_f64(args, "x")?.map(|v| json!(v)));
    insert_opt(&mut p, "y", opt_f64(args, "y")?.map(|v| json!(v)));
    insert_opt(&mut p, "width", opt_min_f64(args, "width", 0.01)?.map(|v| json!(v)));
    insert_opt(&mut p, "height", opt_min_f64(args, "height", 0.01)?.map(|v| json!(v)));
    insert_opt(&mut p, "fills", opt_array(args, "fills")?.map(|a| Value::Array(a.clone())));
    insert_opt(&mut p, "cornerRadius", opt_min_f64(args, "corner_radius", 0.0)?.map(|v| json!(v)));
    insert_opt(
        &mut p,
        "layoutMode",
        opt_enum(args, "layout_mode", &["NONE", "HORIZONTAL", "VERTICAL"])?.map(|s| json!(s)),
    );
    insert_opt(&mut p, "itemSpacing", opt_f64(args, "item_spacing")?.map(|v| json!(v)));
    insert_opt(&mut p, "paddingLeft", opt_min_f64(args, "padding_left", 0.0)?.map(|v| json!(v)));
    insert_opt(&mut p, "paddingRight", opt_min_f64(args, "padding_right", 0.0)?.map(|v| json!(v)));
    insert_opt(&mut p, "paddingTop", opt_min_f64(args, "padding_top", 0.0)?.map(|v| json!(v)));
    insert_opt(&mut p, "paddingBottom", opt_min_f64(args, "padding_bottom", 0.0)?.map(|v| json!(v)));
    insert_opt(
        &mut p,
        "primaryAxisAlignItems",
        opt_enum(args, "primary_axis_align_items", &["MIN", "MAX", "CENTER", "SPACE_BETWEEN"])?
            .map(|s| json!(s)),
    );
    insert_opt(
        &mut p,
        "counterAxisAlignItems",
        opt_enum(args, "counter_axis_align_items", &["MIN", "MAX", "CENTER", "BASELINE"])?
            .map(|s| json!(s)),
    );
    let val = relay.call_plugin("create_frame", Value::Object(p)).await?;
    Ok(json_content(&val, compact))
}

async fn create_text(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let mut p = Map::new();
    insert_opt(&mut p, "parentId", opt_str(args, "parent_id")?.map(|s| json!(s)));
    insert_opt(&mut p, "name", opt_str(args, "name")?.map(|s| json!(s)));
    insert_opt(&mut p, "characters", opt_str(args, "characters")?.map(|s| json!(s)));
    insert_opt(&mut p, "fontName", opt_font_name(args, "font_name")?);
    insert_opt(&mut p, "fontSize", opt_f64(args, "font_size")?.map(|v| json!(v)));
    insert_opt(&mut p, "fills", opt_array(args, "fills")?.map(|a| Value::Array(a.clone())));
    insert_opt(
        &mut p,
        "textAlignHorizontal",
        opt_enum(args, "text_align_horizontal", &["LEFT", "CENTER", "RIGHT", "JUSTIFIED"])?
            .map(|s| json!(s)),
    );
    insert_opt(
        &mut p,
        "textAutoResize",
        opt_enum(args, "text_auto_resize", &["NONE", "WIDTH_AND_HEIGHT", "HEIGHT", "TRUNCATE"])?
            .map(|s| json!(s)),
    );
    insert_opt(&mut p, "x", opt_f64(args, "x")?.map(|v| json!(v)));
    insert_opt(&mut p, "y", opt_f64(args, "y")?.map(|v| json!(v)));
    insert_opt(&mut p, "width", opt_min_f64(args, "width", 0.01)?.map(|v| json!(v)));
    insert_opt(&mut p, "height", opt_min_f64(args, "height", 0.01)?.map(|v| json!(v)));
    let val = relay.call_plugin("create_text", Value::Object(p)).await?;
    Ok(json_content(&val, compact))
}

async fn set_properties(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let node_id = require_str(args, "node_id")?;
    let props = args
        .get("properties")
        .filter(|v| v.is_object())
        .cloned()
        .ok_or_else(|| "missing required object argument: properties".to_string())?;
    let val = relay
        .call_plugin(
            "set_properties",
            json!({ "nodeId": node_id, "properties": props }),
        )
        .await?;
    Ok(json_content(&val, compact))
}

async fn delete_node(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let node_id = require_str(args, "node_id")?;
    let val = relay
        .call_plugin("delete_node", json!({ "nodeId": node_id }))
        .await?;
    Ok(json_content(&val, compact))
}

async fn clone_node(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let node_id = require_str(args, "node_id")?;
    let mut p = Map::new();
    p.insert("nodeId".to_string(), json!(node_id));
    insert_opt(&mut p, "parentId", opt_str(args, "parent_id")?.map(|s| json!(s)));
    insert_opt(&mut p, "x", opt_f64(args, "x")?.map(|v| json!(v)));
    insert_opt(&mut p, "y", opt_f64(args, "y")?.map(|v| json!(v)));
    let val = relay.call_plugin("clone_node", Value::Object(p)).await?;
    Ok(json_content(&val, compact))
}

async fn set_fills(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let node_id = require_str(args, "node_id")?;
    let fills = require_array(args, "fills")?;
    let val = relay
        .call_plugin("set_fills", json!({ "nodeId": node_id, "fills": fills }))
        .await?;
    Ok(json_content(&val, compact))
}

async fn set_strokes(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let node_id = require_str(args, "node_id")?;
    let strokes = require_array(args, "strokes")?;
    let mut p = Map::new();
    p.insert("nodeId".to_string(), json!(node_id));
    p.insert("strokes".to_string(), Value::Array(strokes.clone()));
    insert_opt(
        &mut p,
        "strokeWeight",
        opt_min_f64(args, "stroke_weight", 0.0)?.map(|v| json!(v)),
    );
    let val = relay.call_plugin("set_strokes", Value::Object(p)).await?;
    Ok(json_content(&val, compact))
}

async fn set_effects(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let node_id = require_str(args, "node_id")?;
    let effects = require_array(args, "effects")?;
    let val = relay
        .call_plugin("set_effects", json!({ "nodeId": node_id, "effects": effects }))
        .await?;
    Ok(json_content(&val, compact))
}

async fn import_component(
    args: &Value,
    relay: &RelayClient,
    compact: bool,
) -> Result<Value, String> {
    let key = require_str(args, "component_key")?;
    let mut p = Map::new();
    p.insert("componentKey".to_string(), json!(key));
    insert_opt(&mut p, "parentId", opt_str(args, "parent_id")?.map(|s| json!(s)));
    insert_opt(&mut p, "x", opt_f64(args, "x")?.map(|v| json!(v)));
    insert_opt(&mut p, "y", opt_f64(args, "y")?.map(|v| json!(v)));
    let val = relay.call_plugin("import_component", Value::Object(p)).await?;
    Ok(json_content(&val, compact))
}

async fn set_image_fill(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let node_id = require_str(args, "node_id")?;
    let scale_mode =
        opt_enum(args, "scale_mode", &["FILL", "FIT", "CROP", "TILE"])?.unwrap_or("FILL");
    let image_base64 = opt_str(args, "image_base64")?;
    let image_url = opt_str(args, "image_url")?;

    let raw_b64 = if let Some(b64) = image_base64.filter(|s| !s.is_empty()) {
        b64.to_string()
    } else if let Some(url_str) = image_url.filter(|s| !s.is_empty()) {
        let fetched = fetch_image_safe(url_str).await?;
        base64::engine::general_purpose::STANDARD.encode(&fetched)
    } else {
        return Err("pass image_url or image_base64".to_string());
    };

    let clean_b64 = clean_base64_input(&raw_b64);
    let max_b64_len = (MAX_IMAGE_BYTES * 4 / 3) + 4;
    if clean_b64.len() > max_b64_len {
        return Err(format!(
            "image base64 too large: {} chars (max {max_b64_len})",
            clean_b64.len()
        ));
    }
    let val = relay
        .call_plugin(
            "set_image_fill",
            json!({
                "nodeId": node_id,
                "base64": clean_b64,
                "scaleMode": scale_mode,
            }),
        )
        .await?;
    Ok(json_content(&val, compact))
}

fn validate_image_url(url_str: &str) -> Result<Url, String> {
    let u = Url::parse(url_str).map_err(|_| "invalid image_url".to_string())?;
    match u.scheme() {
        "https" | "http" => {}
        other => return Err(format!("unsupported URL protocol: {other}:")),
    }
    if !u.username().is_empty() || u.password().is_some() {
        return Err("image_url must not contain credentials".to_string());
    }
    let host = u
        .host_str()
        .ok_or_else(|| "invalid image_url (missing host)".to_string())?;
    if is_private_host(host) {
        return Err(format!("blocked private/local host: {host}"));
    }
    Ok(u)
}

async fn fetch_image_safe(url_str: &str) -> Result<Vec<u8>, String> {
    let validated = validate_image_url(url_str)?;
    let href = validated.to_string();

    tokio::task::spawn_blocking(move || -> Result<Vec<u8>, String> {
        let agent = image_http_agent();

        // Manual redirect handling (max 5) so every hop is SSRF-validated and HTTPS cannot downgrade.
        let mut current = href;
        let mut was_https = current.starts_with("https://");
        for _ in 0..=5 {
            let parsed = validate_image_url(&current)?;
            if was_https && parsed.scheme() != "https" {
                return Err("blocked HTTPS to HTTP redirect downgrade".to_string());
            }
            was_https = parsed.scheme() == "https";
            let mut resp = agent
                .get(parsed.as_str())
                .call()
                .map_err(|e| format!("image fetch failed: {e}"))?;
            let status = resp.status().as_u16();
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let loc = resp
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .ok_or_else(|| format!("image redirect ({status}) missing Location header"))?;
                let next = parsed
                    .join(loc)
                    .map_err(|e| format!("invalid redirect URL: {e}"))?;
                current = next.to_string();
                continue;
            }
            if !(200..300).contains(&status) {
                return Err(format!("image fetch failed: HTTP {status}"));
            }
            if let Some(ct) = resp.headers().get("content-type").and_then(|v| v.to_str().ok()) {
                let mime = ct.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
                if !mime.is_empty()
                    && mime != "application/octet-stream"
                    && (!mime.starts_with("image/") || mime == "image/svg+xml")
                {
                    return Err(format!("unexpected image Content-Type: {mime}"));
                }
            }
            if let Some(cl) = resp
                .headers()
                .get("content-length")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<usize>().ok())
            {
                if cl > MAX_IMAGE_BYTES {
                    return Err(format!("image too large: {cl} bytes (max {MAX_IMAGE_BYTES})"));
                }
            }
            let mut buf = Vec::new();
            let mut limited = resp
                .body_mut()
                .as_reader()
                .take((MAX_IMAGE_BYTES as u64) + 1);
            limited
                .read_to_end(&mut buf)
                .map_err(|e| format!("failed reading image response: {e}"))?;
            if buf.is_empty() {
                return Err("image fetch returned empty body".to_string());
            }
            if buf.len() > MAX_IMAGE_BYTES {
                return Err(format!(
                    "image too large: >{MAX_IMAGE_BYTES} bytes (max {MAX_IMAGE_BYTES})"
                ));
            }
            return Ok(buf);
        }
        Err("image fetch failed: too many redirects".to_string())
    })
    .await
    .map_err(|e| format!("image fetch task failed: {e}"))?
}

async fn set_selection(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let node_ids = require_str_array(args, "node_ids")?;
    let val = relay
        .call_plugin("set_selection", json!({ "nodeIds": node_ids }))
        .await?;
    Ok(json_content(&val, compact))
}

fn read_svg_file_safe(raw_path: &str) -> Result<String, String> {
    let path = Path::new(raw_path);
    if !path.is_absolute() {
        return Err(format!("svg_path must be an absolute path: {raw_path}"));
    }
    if let Some(Component::Prefix(prefix)) = path.components().next() {
        if matches!(
            prefix.kind(),
            Prefix::UNC(_, _) | Prefix::VerbatimUNC(_, _) | Prefix::DeviceNS(_)
        ) {
            return Err(format!("UNC/device paths are not allowed: {raw_path}"));
        }
    }
    let ext_ok = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if !ext_ok {
        return Err(format!("svg_path must end with .svg: {raw_path}"));
    }

    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // libc::O_NOFOLLOW is 0o400000 on Linux, 0x0100 on macOS/BSD.
        #[cfg(target_os = "linux")]
        const O_NOFOLLOW: i32 = 0o400000;
        #[cfg(not(target_os = "linux"))]
        const O_NOFOLLOW: i32 = 0x0100;
        opts.custom_flags(O_NOFOLLOW);
    }
    #[cfg(not(unix))]
    {
        let sym_meta = std::fs::symlink_metadata(path)
            .map_err(|e| format!("cannot stat svg_path '{raw_path}': {e}"))?;
        if sym_meta.file_type().is_symlink() {
            return Err(format!("svg_path must not be a symlink: {raw_path}"));
        }
    }

    let file = opts
        .open(path)
        .map_err(|e| format!("cannot open svg_path '{raw_path}': {e}"))?;
    let meta = file
        .metadata()
        .map_err(|e| format!("cannot stat svg_path '{raw_path}': {e}"))?;
    if !meta.is_file() {
        return Err(format!("svg_path is not a regular file: {raw_path}"));
    }
    if meta.len() > MAX_SVG_BYTES {
        return Err(format!(
            "svg file too large: {} bytes (max {MAX_SVG_BYTES})",
            meta.len()
        ));
    }

    let mut buf = Vec::new();
    file.take(MAX_SVG_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("cannot read svg_path '{raw_path}': {e}"))?;
    if buf.len() as u64 > MAX_SVG_BYTES {
        return Err(format!("svg file too large: >{MAX_SVG_BYTES} bytes (max {MAX_SVG_BYTES})"));
    }
    String::from_utf8(buf).map_err(|e| format!("svg_path is not valid UTF-8: {e}"))
}

async fn create_svg(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let svg_content = opt_str(args, "svg_content")?;
    let svg_path = opt_str(args, "svg_path")?;
    let parent_id = opt_str(args, "parent_id")?;
    let node_name = opt_str(args, "name")?;
    let x = opt_f64(args, "x")?;
    let y = opt_f64(args, "y")?;
    let width = opt_pos_f64(args, "width")?;
    let height = opt_pos_f64(args, "height")?;
    let color = opt_str(args, "color")?;

    let svg = if let Some(s) = svg_content.filter(|s| !s.is_empty()) {
        if s.len() as u64 > MAX_SVG_BYTES {
            return Err(format!(
                "svg_content too large: {} bytes (max {MAX_SVG_BYTES})",
                s.len()
            ));
        }
        s.to_string()
    } else if let Some(p) = svg_path.filter(|s| !s.is_empty()) {
        let p_owned = p.to_string();
        tokio::task::spawn_blocking(move || read_svg_file_safe(&p_owned))
            .await
            .map_err(|e| format!("svg read task failed: {e}"))??
    } else {
        return Err("pass svg_content or svg_path".to_string());
    };

    let norm_color = match color {
        Some(c) if !c.is_empty() => Some(normalize_hex(c)?),
        _ => None,
    };

    let svg_json = js_literal(&svg)?;
    let name_json = js_literal(&node_name)?;
    let parent_json = js_literal(&parent_id)?;
    let color_json = js_literal(&norm_color)?;
    let set_x = x.is_some();
    let x_val = x.unwrap_or(0.0);
    let set_y = y.is_some();
    let y_val = y.unwrap_or(0.0);
    let w_json = width.map(|v| v.to_string()).unwrap_or_else(|| "null".to_string());
    let h_json = height.map(|v| v.to_string()).unwrap_or_else(|| "null".to_string());

    let code = format!(
        r#"
      const svg = {svg_json};
      const node = figma.createNodeFromSvg(svg);
      try {{
        const nodeName = {name_json};
        if (nodeName) node.name = nodeName;

        const parentId = {parent_json};
        if (parentId) {{
          const parent = await figma.getNodeByIdAsync(parentId);
          if (!parent || !("appendChild" in parent)) {{
            throw new Error("Parent frame not found: " + parentId);
          }}
          if (parent.type === "PAGE" && typeof parent.loadAsync === "function") await parent.loadAsync();
          parent.appendChild(node);
        }} else {{
          figma.currentPage.appendChild(node);
        }}

        if ({set_x}) node.x = {x_val};
        if ({set_y}) node.y = {y_val};

        const targetW = {w_json};
        const targetH = {h_json};
        if (node.width > 0 && node.height > 0) {{
          const scale = targetW && targetH
            ? Math.min(targetW / node.width, targetH / node.height)
            : targetW
              ? targetW / node.width
              : targetH
                ? targetH / node.height
                : null;
          if (scale !== null && Number.isFinite(scale) && scale > 0) node.rescale(scale);
        }}

        const hexColor = {color_json};
        if (hexColor) {{
          const rgb = {{
            r: parseInt(hexColor.substring(0, 2), 16) / 255,
            g: parseInt(hexColor.substring(2, 4), 16) / 255,
            b: parseInt(hexColor.substring(4, 6), 16) / 255
          }};
          const applyColor = (n) => {{
            if ("fills" in n && Array.isArray(n.fills) && n.fills.length > 0) {{
              n.fills = [{{ type: "SOLID", color: rgb }}];
            }}
            if ("strokes" in n && Array.isArray(n.strokes) && n.strokes.length > 0) {{
              n.strokes = [{{ type: "SOLID", color: rgb }}];
            }}
            if ("children" in n && Array.isArray(n.children)) {{
              for (const c of n.children) applyColor(c);
            }}
          }};
          applyColor(node);
        }}

        return {{
          id: node.id,
          name: node.name,
          type: node.type,
          x: Math.round(node.x),
          y: Math.round(node.y),
          width: Math.round(node.width),
          height: Math.round(node.height),
          childrenCount: node.children ? node.children.length : 0
        }};
      }} catch (err) {{
        try {{ node.remove(); }} catch {{}}
        throw err;
      }}
    "#
    );

    let val = relay.exec(&code).await?;
    Ok(json_content(&val, compact))
}

async fn update_text(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let node_id = require_str(args, "node_id")?;
    let characters = require_str(args, "characters")?;
    let font_size = opt_pos_f64(args, "font_size")?;
    let font_name = opt_font_name(args, "font_name")?;
    let color = opt_str(args, "color")?;
    let fills = opt_array(args, "fills")?.cloned();

    let norm_color = match color {
        Some(c) if !c.is_empty() => Some(normalize_hex(c)?),
        _ => None,
    };

    let id_json = js_literal(node_id)?;
    let chars_json = js_literal(characters)?;
    let font_json = js_literal(&font_name)?;
    let size_json = font_size
        .map(|v| v.to_string())
        .unwrap_or_else(|| "null".to_string());
    let color_json = js_literal(&norm_color)?;
    let fills_json = js_literal(&fills)?;

    let code = format!(
        r#"
      const node = await figma.getNodeByIdAsync({id_json});
      if (!node) throw new Error("Node not found: " + {id_json});
      if (node.type !== "TEXT") throw new Error("Node is not a TEXT node: " + node.type);

      // 1. Preload target or existing fonts (deduplicated) without clobbering mixed runs
      const targetFont = {font_json};
      if (targetFont) {{
        await figma.loadFontAsync(targetFont);
        node.fontName = targetFont;
      }} else {{
        const loadedFonts = new Set();
        const loadFontSafe = async (fn) => {{
          if (!fn || fn === figma.mixed) return;
          const key = fn.family + "::" + fn.style;
          if (!loadedFonts.has(key)) {{
            loadedFonts.add(key);
            await figma.loadFontAsync(fn);
          }}
        }};
        if (node.fontName !== figma.mixed) {{
          await loadFontSafe(node.fontName);
        }} else if (typeof node.getStyledTextSegments === "function") {{
          for (const s of node.getStyledTextSegments(["fontName"])) {{
            await loadFontSafe(s.fontName);
          }}
        }} else {{
          for (let i = 0; i < node.characters.length; i++) {{
            await loadFontSafe(node.getRangeFontName(i, i + 1));
          }}
        }}
      }}

      // 2. Update characters
      node.characters = {chars_json};

      // 3. Update optional properties
      const targetSize = {size_json};
      if (targetSize !== null) node.fontSize = targetSize;

      const hexColor = {color_json};
      if (hexColor) {{
        node.fills = [{{
          type: "SOLID",
          color: {{
            r: parseInt(hexColor.substring(0, 2), 16) / 255,
            g: parseInt(hexColor.substring(2, 4), 16) / 255,
            b: parseInt(hexColor.substring(4, 6), 16) / 255
          }}
        }}];
      }} else {{
        const targetFills = {fills_json};
        if (targetFills) node.fills = targetFills;
      }}

      return {{
        id: node.id,
        name: node.name,
        characters: node.characters,
        fontSize: node.fontSize,
        fontName: node.fontName,
        width: Math.round(node.width),
        height: Math.round(node.height)
      }};
    "#
    );

    let val = relay.exec(&code).await?;
    Ok(json_content(&val, compact))
}

async fn tidy_layout(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let node_id = require_str(args, "node_id")?;
    let mode = opt_enum(args, "mode", &["PIXEL_GRID", "AUTO_LAYOUT"])?.unwrap_or("PIXEL_GRID");
    let layout_mode = opt_enum(args, "layout_mode", &["HORIZONTAL", "VERTICAL"])?;
    let item_spacing = opt_f64(args, "item_spacing")?;
    let corner_radius = opt_min_f64(args, "corner_radius", 0.0)?;
    let padding = opt_min_f64(args, "padding", 0.0)?;
    let align_items = opt_enum(args, "align_items", &["MIN", "CENTER", "MAX", "SPACE_BETWEEN"])?;
    let counter_align_items = opt_enum(args, "counter_align_items", &["MIN", "CENTER", "MAX"])?;

    let id_json = js_literal(node_id)?;
    let mode_json = js_literal(mode)?;
    let lm_json = js_literal(layout_mode.unwrap_or("VERTICAL"))?;
    let set_spacing = item_spacing.is_some();
    let spacing_val = item_spacing.unwrap_or(16.0);
    let set_padding = padding.is_some();
    let padding_val = padding.unwrap_or(24.0);
    let set_radius = corner_radius.is_some();
    let radius_val = corner_radius.unwrap_or(16.0);
    let align_json = js_literal(&align_items)?;
    let c_align_json = js_literal(&counter_align_items)?;

    let code = format!(
        r#"
      const node = await figma.getNodeByIdAsync({id_json});
      if (!node) throw new Error("Node not found: " + {id_json});
      if (!("children" in node)) throw new Error("Node has no children to tidy");

      let count = 0;
      if ({mode_json} === "PIXEL_GRID") {{
        try {{
          node.x = Math.round(node.x);
          node.y = Math.round(node.y);
          if ("resize" in node) node.resize(Math.round(node.width), Math.round(node.height));
        }} catch {{}}
        for (const child of node.children) {{
          try {{
            child.x = Math.round(child.x);
            child.y = Math.round(child.y);
            if ("resize" in child) {{
              child.resize(Math.round(child.width), Math.round(child.height));
            }}
          }} catch {{}}
          count++;
        }}
      }} else if ({mode_json} === "AUTO_LAYOUT") {{
        if (!("layoutMode" in node)) throw new Error("Node does not support AUTO_LAYOUT: " + node.type);
        const rawLm = {lm_json};
        const lm = (rawLm === "HORIZONTAL" || rawLm === "VERTICAL") ? rawLm : "VERTICAL";
        node.layoutMode = lm;
        if ({set_spacing}) node.itemSpacing = {spacing_val};
        if ({set_padding}) {{
          const p = {padding_val};
          node.paddingLeft = p;
          node.paddingRight = p;
          node.paddingTop = p;
          node.paddingBottom = p;
        }}
        if ({set_radius}) node.cornerRadius = {radius_val};
        const align = {align_json};
        if (align && "primaryAxisAlignItems" in node) node.primaryAxisAlignItems = align;
        const cAlign = {c_align_json};
        if (cAlign && "counterAxisAlignItems" in node) node.counterAxisAlignItems = cAlign;
        count = node.children.length;
      }}

      return {{
        id: node.id,
        name: node.name,
        mode: {mode_json},
        childrenCount: count,
        width: Math.round(node.width),
        height: Math.round(node.height)
      }};
    "#
    );

    let val = relay.exec(&code).await?;
    Ok(json_content(&val, compact))
}

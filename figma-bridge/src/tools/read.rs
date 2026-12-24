use base64::Engine;
use serde_json::{json, Map, Value};

use crate::relay_client::RelayClient;
use crate::tools::{
    image_content, insert_opt, json_content, opt_array, opt_bool, opt_enum, opt_f64,
    opt_i64_range, opt_pos_f64, opt_str, read_only_ann, require_str, require_str_array,
    text_content, tool_spec,
};
use crate::util::{
    js_literal, normalize_hex, now_ms, parse_finite_number, wildcard_to_regex_source, MAX_SCALE,
    SELECTION_CACHE_MS,
};

pub fn specs() -> Vec<Value> {
    vec![
        tool_spec(
            "get_basic_info",
            "Get essential context about the current file in one cheap call: file name, every page, the top-level frames (artboards) of the current page with dimensions, font families in use, and local paint styles (design tokens). Call get_basic_info first to understand the canvas situation before any other tool.",
            json!({ "type": "object", "properties": {} }),
            Some(read_only_ann()),
        ),
        tool_spec(
            "find_nodes",
            "Find nodes across the current page by text content and/or computed styles, without walking the tree manually. text matches TEXT node content case-insensitively; * is a wildcard. color matches a hex fill like #ff0000 (solid fills only). filters matches computed styles: style_name is one of background-color, font-size, font-family, opacity, width, height, corner-radius; style_value is the literal value, or a paint-style token name like --accent for background-color, or * for any. All criteria AND together. Returns id, name, type, the bound token if the fill uses a paint style, and what matched. Use it before bulk updates: find first, then set_properties on the ids.",
            json!({
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "Text content to match; * wildcard" },
                    "color": { "type": "string", "description": "Hex fill color to match, e.g. #ff0000" },
                    "filters": {
                        "type": "array",
                        "description": "Computed style filters, ANDed together",
                        "items": {
                            "type": "object",
                            "properties": {
                                "style_name": {
                                    "type": "string",
                                    "enum": [
                                        "background-color",
                                        "font-size",
                                        "font-family",
                                        "opacity",
                                        "width",
                                        "height",
                                        "corner-radius"
                                    ]
                                },
                                "style_value": {
                                    "type": "string",
                                    "description": "Literal value, token name (--accent), or * for any"
                                }
                            },
                            "required": ["style_name", "style_value"]
                        }
                    },
                    "page_id": { "type": "string", "description": "Page to search; defaults to the current page" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 1000, "description": "Max results, default 50" }
                }
            }),
            Some(read_only_ann()),
        ),
        tool_spec(
            "get_guide",
            "Read the usage guide for this server: the recommended workflow (get_basic_info to orient, get_layout before moving things, get_screenshot to verify, find_nodes before bulk edits) and per-tool notes. Call it once before heavy use.",
            json!({
                "type": "object",
                "properties": {
                    "topic": {
                        "type": "string",
                        "enum": ["figma-bridge-instructions"],
                        "description": "Only \"figma-bridge-instructions\" for now"
                    }
                }
            }),
            Some(read_only_ann()),
        ),
        tool_spec(
            "execute",
            "Run arbitrary Figma Plugin API code inside the Figma desktop app. `figma` is in scope. The value of the last expression is returned as JSON. Prefer the named tools (get_basic_info, get_tree, find_nodes, get_layout) for reading; use execute for what they miss. Read before you mutate, get_screenshot after, then notify so the human sees a toast.",
            json!({
                "type": "object",
                "properties": {
                    "code": { "type": "string", "description": "Plugin API code to run" }
                },
                "required": ["code"]
            }),
            None,
        ),
        tool_spec(
            "get_tree",
            "Read the document node tree: ids, names, types, layout, text content (truncated), and sizes. Cheaper than execute for orientation. Returns the subtree under node_id (default: document root), capped by max_depth.",
            json!({
                "type": "object",
                "properties": {
                    "node_id": { "type": "string", "description": "Subtree root; omit for the whole document" },
                    "max_depth": { "type": "integer", "minimum": 0, "description": "Depth cap, default 6" },
                    "filter": { "type": "string", "description": "Regex; only node types matching it are expanded" }
                }
            }),
            Some(read_only_ann()),
        ),
        tool_spec(
            "get_tree_summary",
            "Compact indented text summary of a node's subtree: one line per node with type, name, id, and dimensions. Much cheaper than get_tree or get_jsx for understanding structure. Use it to orient before diving into specific nodes. Depth defaults to 3, max 10; nodes past the depth show a child-count hint.",
            json!({
                "type": "object",
                "properties": {
                    "node_id": { "type": "string", "description": "Subtree root; omit for the current page" },
                    "depth": { "type": "integer", "minimum": 0, "maximum": 10, "description": "Max depth, default 3, max 10" }
                }
            }),
            Some(read_only_ann()),
        ),
        tool_spec(
            "get_node",
            "Full detail for one node: fills, strokes, effects, text style, constraints, absolute transform, children ids.",
            json!({
                "type": "object",
                "properties": { "node_id": { "type": "string" } },
                "required": ["node_id"]
            }),
            Some(read_only_ann()),
        ),
        tool_spec(
            "get_layout",
            "A 2D map of one frame for placing and aligning things. Returns a wireframe image (every child outlined and labelled with id, position and size over a faded screenshot, shared columns as dashed guides, problems in red), an ASCII grid with px rulers, the x positions children share, and issues: overflow past the frame, overlapping nodes, and edges that almost line up with a column. Read it before moving nodes, and again after.",
            json!({
                "type": "object",
                "properties": {
                    "node_id": { "type": "string", "description": "The frame to map" },
                    "cell": { "type": "number", "exclusiveMinimum": 0, "description": "Pixels per character, default 10" },
                    "tolerance": { "type": "number", "description": "Edges within this many px count as aligned, default 2" },
                    "max_depth": { "type": "integer", "minimum": 0, "description": "How deep to open groups and frames, default 4" },
                    "render": { "type": "boolean", "description": "false skips the wireframe image" }
                },
                "required": ["node_id"]
            }),
            Some(read_only_ann()),
        ),
        tool_spec(
            "get_screenshot",
            "Render the canvas (or one node) to an image and return it. This is how you see your work.",
            json!({
                "type": "object",
                "properties": {
                    "viewport": { "type": "boolean", "description": "true: current viewport; false: whole page" },
                    "node_id": { "type": "string", "description": "Render this node instead" },
                    "format": { "type": "string", "enum": ["png", "jpg"] },
                    "scale": { "type": "number", "exclusiveMinimum": 0, "description": "Export scale, default 1" }
                }
            }),
            Some(read_only_ann()),
        ),
        tool_spec(
            "get_selection",
            "What the human has selected in Figma right now with deep inspection: id, name, type, geometry (x, y, w, h, rotation), text content, styles (fills, strokes, effects), parent context, ancestor hierarchy path, and top-level artboard frame. Use this tool FIRST before any revision to identify the exact element the user has selected and perform surgical in-place edits without modifying unrelated elements.",
            json!({ "type": "object", "properties": {} }),
            Some(read_only_ann()),
        ),
        tool_spec(
            "get_computed_styles",
            "Get computed styles for one or more nodes in one call: fills and strokes as hex (or paint type for non-solid), font family/size/style for text, cornerRadius, opacity. Returns a map of nodeId to styles. Use it to read exact values before a bulk find_nodes or set_properties.",
            json!({
                "type": "object",
                "properties": {
                    "node_ids": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Node IDs to read"
                    }
                },
                "required": ["node_ids"]
            }),
            Some(read_only_ann()),
        ),
        tool_spec(
            "get_fill_image",
            "Extract the image data from a node that has an image fill. Returns base64 image bytes. Errors if the node has no image fill; use get_screenshot for those.",
            json!({
                "type": "object",
                "properties": { "node_id": { "type": "string" } },
                "required": ["node_id"]
            }),
            Some(read_only_ann()),
        ),
        tool_spec(
            "export_node",
            "Export one node as png/jpg/svg/pdf and return the bytes (base64 for png/jpg, text for svg).",
            json!({
                "type": "object",
                "properties": {
                    "node_id": { "type": "string" },
                    "format": { "type": "string", "enum": ["png", "jpg", "svg", "pdf"] },
                    "scale": { "type": "number", "exclusiveMinimum": 0, "description": "Raster scale, default 2" }
                },
                "required": ["node_id"]
            }),
            Some(read_only_ann()),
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
        "get_basic_info" => get_basic_info(relay, compact).await,
        "find_nodes" => find_nodes(args, relay, compact).await,
        "get_guide" => get_guide(args),
        "execute" => execute(args, relay, compact).await,
        "get_tree" => get_tree(args, relay, compact).await,
        "get_tree_summary" => get_tree_summary(args, relay, compact).await,
        "get_node" => get_node(args, relay, compact).await,
        "get_layout" => get_layout(args, relay).await,
        "get_screenshot" => get_screenshot(args, relay).await,
        "get_selection" => get_selection(relay, compact).await,
        "get_computed_styles" => get_computed_styles(args, relay, compact).await,
        "get_fill_image" => get_fill_image(args, relay).await,
        "export_node" => export_node(args, relay).await,
        _ => return None,
    };
    Some(res)
}

async fn get_basic_info(relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let code = r#"return (async () => {
  const file = figma.root;
  const page = figma.currentPage;
  const fonts = new Set();
  for (const n of page.findAll(n => n.type === "TEXT")) {
    try {
      if (n.fontName && n.fontName !== figma.mixed && n.fontName.family) {
        fonts.add(n.fontName.family);
      } else if (typeof n.getStyledTextSegments === "function") {
        for (const seg of n.getStyledTextSegments(["fontName"])) {
          if (seg.fontName && seg.fontName.family) fonts.add(seg.fontName.family);
        }
      }
    } catch {}
  }
  return {
    fileName: file.name,
    pages: file.children.map(p => ({ id: p.id, name: p.name })),
    currentPage: { id: page.id, name: page.name },
    artboards: page.children.map(c => ({
      id: c.id, name: c.name, type: c.type,
      width: "width" in c ? c.width : null,
      height: "height" in c ? c.height : null,
      x: "x" in c ? c.x : null, y: "y" in c ? c.y : null,
    })),
    fonts: [...fonts],
    paintStyles: (await figma.getLocalPaintStylesAsync()).map(s => ({ name: s.name, id: s.id })),
  };
})()"#;
    let val = relay.exec(code).await?;
    Ok(json_content(&val, compact))
}

async fn find_nodes(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let text_arg = opt_str(args, "text")?;
    let color_arg = opt_str(args, "color")?;
    let filters = opt_array(args, "filters")?;
    let page_id = opt_str(args, "page_id")?;
    let limit = opt_i64_range(args, "limit", Some(1), Some(1000))?.unwrap_or(50);

    let has_text = text_arg.is_some_and(|s| !s.is_empty());
    let has_color = color_arg.is_some_and(|s| !s.is_empty());
    let has_filters = filters.is_some_and(|a| !a.is_empty());
    if !has_text && !has_color && !has_filters {
        return Err("pass text, color, filters, or a combination".to_string());
    }

    let esc = |s: &str| js_literal(s).unwrap_or_else(|_| "\"\"".to_string());
    let solid_hex = |hex: &str| -> Result<String, String> {
        let norm = normalize_hex(hex)?;
        Ok(format!(
            "\"fills\" in n && Array.isArray(n.fills) && n.fills.some(f => f.visible !== false && f.type === \"SOLID\" && f.color && ((Math.min(255, Math.max(0, Math.round(f.color.r*255)))<<16) | (Math.min(255, Math.max(0, Math.round(f.color.g*255)))<<8) | Math.min(255, Math.max(0, Math.round(f.color.b*255)))).toString(16).padStart(6,\"0\") === {})",
            esc(&norm)
        ))
    };

    let mut checks = Vec::new();
    let mut matched = Vec::new();

    if let Some(t) = text_arg.filter(|s| !s.is_empty()) {
        let re = wildcard_to_regex_source(t)?;
        checks.push(format!(
            "n.type === \"TEXT\" && new RegExp({}, \"i\").test(n.characters)",
            esc(&re)
        ));
        matched.push(format!("{{ textValue: {} }}", esc(t)));
    }
    if let Some(c) = color_arg.filter(|s| !s.is_empty()) {
        checks.push(solid_hex(c)?);
        matched.push(format!(
            "{{ styleName: \"background-color\", styleValue: {} }}",
            esc(c)
        ));
    }
    if let Some(flist) = filters {
        let allowed = [
            "background-color",
            "font-size",
            "font-family",
            "opacity",
            "width",
            "height",
            "corner-radius",
        ];
        for f in flist {
            let sname = opt_enum(f, "style_name", &allowed)?
                .ok_or_else(|| "filter requires style_name".to_string())?;
            let sval = require_str(f, "style_value")?;
            if sval == "*" {
                let expr = match sname {
                    "background-color" => "\"fills\" in n && Array.isArray(n.fills) && n.fills.some(f => f.visible !== false)",
                    "font-size" => "n.type === \"TEXT\" && typeof n.fontSize === \"number\"",
                    "font-family" => "n.type === \"TEXT\" && n.fontName && typeof n.fontName === \"object\"",
                    "opacity" => "\"opacity\" in n && typeof n.opacity === \"number\"",
                    "width" => "\"width\" in n && typeof n.width === \"number\"",
                    "height" => "\"height\" in n && typeof n.height === \"number\"",
                    _ => "\"cornerRadius\" in n && typeof n.cornerRadius === \"number\"",
                };
                checks.push(expr.to_string());
                matched.push(format!(
                    "{{ styleName: {}, styleValue: \"*\" }}",
                    esc(sname)
                ));
                continue;
            }
            match sname {
                "background-color" => {
                    if let Some(tok) = sval.strip_prefix("--") {
                        checks.push(format!(
                            "\"fillStyleId\" in n && typeof n.fillStyleId === \"string\" && styleNames[n.fillStyleId] && styleNames[n.fillStyleId].split(\"/\").pop() === {}",
                            esc(tok)
                        ));
                    } else {
                        checks.push(solid_hex(sval)?);
                    }
                }
                "font-size" => {
                    let num = parse_finite_number(sname, sval)?;
                    checks.push(format!(
                        "n.type === \"TEXT\" && typeof n.fontSize === \"number\" && Math.abs(n.fontSize - {num}) < 0.01"
                    ));
                }
                "font-family" => {
                    checks.push(format!(
                        "n.type === \"TEXT\" && n.fontName && typeof n.fontName === \"object\" && n.fontName.family === {}",
                        esc(sval)
                    ));
                }
                "opacity" => {
                    let num = parse_finite_number(sname, sval)?;
                    checks.push(format!(
                        "\"opacity\" in n && Math.abs(n.opacity - {num}) < 0.01"
                    ));
                }
                "width" => {
                    let num = parse_finite_number(sname, sval)?;
                    checks.push(format!("\"width\" in n && Math.abs(n.width - {num}) < 0.01"));
                }
                "height" => {
                    let num = parse_finite_number(sname, sval)?;
                    checks.push(format!(
                        "\"height\" in n && Math.abs(n.height - {num}) < 0.01"
                    ));
                }
                _ => {
                    let num = parse_finite_number(sname, sval)?;
                    checks.push(format!(
                        "\"cornerRadius\" in n && typeof n.cornerRadius === \"number\" && Math.abs(n.cornerRadius - {num}) < 0.01"
                    ));
                }
            }
            matched.push(format!(
                "{{ styleName: {}, styleValue: {} }}",
                esc(sname),
                esc(sval)
            ));
        }
    }
    if checks.is_empty() {
        checks.push("true".to_string());
    }

    let page_expr = match page_id {
        Some(pid) => format!("await figma.getNodeByIdAsync({})", esc(pid)),
        None => "figma.currentPage".to_string(),
    };

    let code = format!(
        r#"return (async () => {{
  const styleNames = {{}};
  for (const s of (await figma.getLocalPaintStylesAsync())) styleNames[s.id] = s.name;
  const page = {page_expr};
  if (!page) throw new Error("page not found");
  if (page.type === "PAGE" && typeof page.loadAsync === "function") await page.loadAsync();
  if (!("findAll" in page)) throw new Error("node is not searchable");
  const out = [];
  for (const n of page.findAll(n => {check_expr})) {{
    const entry = {{ id: n.id, name: n.name, type: n.type }};
    try {{
      if ("fillStyleId" in n && typeof n.fillStyleId === "string" && styleNames[n.fillStyleId]) {{
        entry.token = styleNames[n.fillStyleId];
      }}
    }} catch {{}}
    out.push(entry);
    if (out.length >= {limit}) break;
  }}
  return {{ matches: out, page: page.name, matched: [{matched_expr}] }};
}})()"#,
        check_expr = checks.join(" && "),
        matched_expr = matched.join(", "),
    );

    let val = relay.exec(&code).await?;
    Ok(json_content(&val, compact))
}

fn get_guide(args: &Value) -> Result<Value, String> {
    let _ = opt_enum(args, "topic", &["figma-bridge-instructions"])?;
    let guide = [
        "figma-bridge workflow:",
        "1. get_basic_info — orient: file, pages, artboards, fonts, paint styles.",
        "2. get_tree / get_node — structure and detail for a subtree or node.",
        "3. get_layout — 2D map of a frame before moving or aligning anything; call again after.",
        "4. find_nodes — locate every node matching text, a fill color, or computed styles (font size, family, opacity, dimensions, corner radius, paint-style tokens) before bulk edits.",
        "5. Mutate with create_frame / create_text / set_properties / set_fills / set_strokes / set_effects / set_image_fill / clone_node / delete_node.",
        "6. get_screenshot — verify visually after every mutation batch.",
        "7. notify — toast the human when a step completes.",
        "Notes:",
        "- execute runs arbitrary Plugin API code; prefer the named tools, fall back to execute for anything they miss.",
        "- Fonts must be loaded before use: await figma.loadFontAsync({family, style}) inside execute.",
        "- set_selection scrolls the human to the nodes you are editing.",
    ]
    .join("\n");
    Ok(text_content(&guide))
}

async fn execute(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let code = require_str(args, "code")?;
    let val = relay.exec(code).await?;
    Ok(json_content(&val, compact))
}

async fn get_tree(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let mut params = Map::new();
    insert_opt(
        &mut params,
        "nodeId",
        opt_str(args, "node_id")?.map(|s| json!(s)),
    );
    insert_opt(
        &mut params,
        "maxDepth",
        opt_i64_range(args, "max_depth", Some(0), None)?.map(|v| json!(v)),
    );
    insert_opt(
        &mut params,
        "filter",
        opt_str(args, "filter")?.map(|s| json!(s)),
    );
    let val = relay.call_plugin("get_tree", Value::Object(params)).await?;
    Ok(json_content(&val, compact))
}

async fn get_tree_summary(
    args: &Value,
    relay: &RelayClient,
    compact: bool,
) -> Result<Value, String> {
    let id_expr = match opt_str(args, "node_id")? {
        Some(id) => js_literal(id)?,
        None => "null".to_string(),
    };
    let depth = opt_i64_range(args, "depth", Some(0), Some(10))?.unwrap_or(3);
    let code = format!(
        r#"return (async () => {{
  const root = {id_expr} ? await figma.getNodeByIdAsync({id_expr}) : figma.currentPage;
  if (!root) throw new Error("node not found");
  if (root.type === "PAGE" && typeof root.loadAsync === "function") await root.loadAsync();
  const max = {depth};
  const out = [];
  function walk(n, d, pad) {{
    const size = ("width" in n && "height" in n) ? Math.round(n.width) + "x" + Math.round(n.height) : "?";
    out.push(pad + n.type + " " + JSON.stringify(n.name) + " " + n.id + " " + size);
    if ("children" in n) {{
      if (d >= max) {{ if (n.children.length) out.push(pad + "  ... " + n.children.length + " children"); return; }}
      for (const c of n.children) walk(c, d + 1, pad + "  ");
    }}
  }}
  walk(root, 0, "");
  return {{ summary: out.join("\n"), lines: out.length }};
}})()"#
    );
    let val = relay.exec(&code).await?;
    Ok(json_content(&val, compact))
}

async fn get_node(args: &Value, relay: &RelayClient, compact: bool) -> Result<Value, String> {
    let node_id = require_str(args, "node_id")?;
    let val = relay
        .call_plugin("get_node", json!({ "nodeId": node_id }))
        .await?;
    Ok(json_content(&val, compact))
}

async fn get_layout(args: &Value, relay: &RelayClient) -> Result<Value, String> {
    let node_id = require_str(args, "node_id")?;
    let mut params = Map::new();
    params.insert("nodeId".to_string(), json!(node_id));
    insert_opt(
        &mut params,
        "cell",
        opt_pos_f64(args, "cell")?.map(|v| json!(v)),
    );
    insert_opt(
        &mut params,
        "tolerance",
        opt_f64(args, "tolerance")?.map(|v| json!(v)),
    );
    insert_opt(
        &mut params,
        "maxDepth",
        opt_i64_range(args, "max_depth", Some(0), None)?.map(|v| json!(v)),
    );
    insert_opt(
        &mut params,
        "render",
        opt_bool(args, "render")?.map(|v| json!(v)),
    );

    let r = relay.call_plugin("get_layout", Value::Object(params)).await?;
    let mut obj = match r {
        Value::Object(m) => m,
        other => return Ok(text_content(&other.to_string())),
    };
    let map = obj
        .remove("map")
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    let img = obj.remove("image");
    let mut content = Vec::new();
    let mut note_suffix = String::new();
    if let Some(Value::Object(img_obj)) = img {
        if let (Some(data), Some(mime)) = (
            img_obj.get("data").and_then(Value::as_str),
            img_obj.get("mimeType").and_then(Value::as_str),
        ) {
            content.push(image_content(data, mime));
        }
        if let Some(note) = img_obj.get("note").and_then(Value::as_str) {
            note_suffix = format!("\n\nnote: {note}");
        }
    }
    let rest_pretty = serde_json::to_string_pretty(&Value::Object(obj)).unwrap_or_default();
    let txt = format!("{map}\n\n{rest_pretty}{note_suffix}");
    if let Some(arr) = text_content(&txt).as_array() {
        content.extend(arr.clone());
    }
    Ok(Value::Array(content))
}

async fn get_screenshot(args: &Value, relay: &RelayClient) -> Result<Value, String> {
    let mut params = Map::new();
    insert_opt(
        &mut params,
        "viewport",
        opt_bool(args, "viewport")?.map(|v| json!(v)),
    );
    insert_opt(
        &mut params,
        "nodeId",
        opt_str(args, "node_id")?.map(|s| json!(s)),
    );
    let format = opt_enum(args, "format", &["png", "jpg"])?.unwrap_or("png");
    let scale = opt_pos_f64(args, "scale")?.unwrap_or(1.0);
    if scale > MAX_SCALE {
        return Err(format!("scale must be <= {MAX_SCALE}"));
    }
    params.insert("format".to_string(), json!(format));
    params.insert("scale".to_string(), json!(scale));

    let r = relay
        .call_plugin("get_screenshot", Value::Object(params))
        .await?;
    let data = r
        .get("data")
        .and_then(Value::as_str)
        .ok_or_else(|| "screenshot response missing image data".to_string())?;
    let mime = r
        .get("mimeType")
        .and_then(Value::as_str)
        .unwrap_or("image/png");
    let mut content = vec![image_content(data, mime)];
    if let Some(note) = r.get("note").and_then(Value::as_str) {
        if let Some(arr) = text_content(note).as_array() {
            content.extend(arr.clone());
        }
    }
    Ok(Value::Array(content))
}

async fn get_selection(relay: &RelayClient, compact: bool) -> Result<Value, String> {
    match relay.call_plugin("get_selection", json!({})).await {
        Ok(res) => Ok(json_content(&res, compact)),
        Err(err) => {
            if let Some(cached) = relay.selection_cache().await {
                if now_ms().saturating_sub(cached.at) < SELECTION_CACHE_MS {
                    let payload = json!({
                        "count": cached.count,
                        "nodes": cached.nodes,
                        "source": "push",
                    });
                    return Ok(json_content(&payload, compact));
                }
            }
            let payload = json!({
                "count": 0,
                "nodes": [],
                "error": err,
            });
            Ok(json_content(&payload, compact))
        }
    }
}

async fn get_computed_styles(
    args: &Value,
    relay: &RelayClient,
    compact: bool,
) -> Result<Value, String> {
    let node_ids = require_str_array(args, "node_ids")?;
    let ids_json = js_literal(&node_ids)?;
    let code = format!(
        r##"return (async () => {{
  const ch = (v) => Math.min(255, Math.max(0, Math.round(v * 255)));
  const hex = (c) => "#" + ((ch(c.r)<<16) | (ch(c.g)<<8) | ch(c.b)).toString(16).padStart(6, "0");
  const paint = (f) => f.type === "SOLID" && f.color ? hex(f.color) : f.type;
  const out = Object.create(null);
  for (const id of {ids_json}) {{
    const n = await figma.getNodeByIdAsync(id);
    if (!n) {{ out[id] = null; continue; }}
    const s = {{}};
    try {{ if ("fills" in n && Array.isArray(n.fills)) s.fills = n.fills.filter(f => f.visible !== false).map(paint); }} catch {{}}
    try {{ if ("strokes" in n && Array.isArray(n.strokes)) s.strokes = n.strokes.filter(f => f.visible !== false).map(paint); }} catch {{}}
    try {{ if (n.type === "TEXT" && typeof n.fontSize === "number") {{ s.fontSize = n.fontSize; if (n.fontName && n.fontName !== figma.mixed) {{ s.fontFamily = n.fontName.family; s.fontStyle = n.fontName.style; }} }} }} catch {{}}
    try {{ if ("cornerRadius" in n && typeof n.cornerRadius === "number") s.cornerRadius = n.cornerRadius; }} catch {{}}
    try {{ if ("opacity" in n) s.opacity = n.opacity; }} catch {{}}
    out[id] = s;
  }}
  return out;
}})()"##
    );
    let val = relay.exec(&code).await?;
    Ok(json_content(&val, compact))
}

async fn get_fill_image(args: &Value, relay: &RelayClient) -> Result<Value, String> {
    let node_id = require_str(args, "node_id")?;
    let id_json = js_literal(node_id)?;
    let code = format!(
        r#"return (async () => {{
  const n = await figma.getNodeByIdAsync({id_json});
  if (!n) throw new Error("node not found");
  const fill = "fills" in n && Array.isArray(n.fills) ? n.fills.find(f => f.type === "IMAGE" && f.visible !== false) : null;
  if (!fill) throw new Error("node has no image fill");
  const img = figma.getImageByHash(fill.imageHash);
  if (!img) throw new Error("image hash not found");
  const bytes = await img.getBytesAsync();
  const b64 = await figma.base64Encode(bytes);
  return {{ data: b64, mimeType: img.getMimeTypeAsync ? await img.getMimeTypeAsync() : "image/png", size: bytes.length }};
}})()"#
    );
    let r = relay.exec(&code).await?;
    let v = r.get("value").unwrap_or(&r);
    let data = v
        .get("data")
        .and_then(Value::as_str)
        .ok_or_else(|| "failed to extract image fill bytes".to_string())?;
    let mime = v
        .get("mimeType")
        .and_then(Value::as_str)
        .unwrap_or("image/png");
    let size_text = match v.get("size") {
        Some(Value::Number(n)) => format!("size: {n} bytes"),
        _ => "size: unknown bytes".to_string(),
    };
    let mut content = vec![image_content(data, mime)];
    if let Some(arr) = text_content(&size_text).as_array() {
        content.extend(arr.clone());
    }
    Ok(Value::Array(content))
}

async fn export_node(args: &Value, relay: &RelayClient) -> Result<Value, String> {
    let node_id = require_str(args, "node_id")?;
    let format = opt_enum(args, "format", &["png", "jpg", "svg", "pdf"])?.unwrap_or("png");
    let mut params = Map::new();
    params.insert("nodeId".to_string(), json!(node_id));
    params.insert("format".to_string(), json!(format));
    let scale = opt_pos_f64(args, "scale")?;
    if let Some(s) = scale {
        if s > MAX_SCALE {
            return Err(format!("scale must be <= {MAX_SCALE}"));
        }
    }
    insert_opt(&mut params, "scale", scale.map(|v| json!(v)));

    let r = relay.call_plugin("export_node", Value::Object(params)).await?;
    let data = r
        .get("data")
        .and_then(Value::as_str)
        .ok_or_else(|| "export_node response missing data".to_string())?;
    let mime = r
        .get("mimeType")
        .and_then(Value::as_str)
        .unwrap_or("application/octet-stream");
    if mime == "image/svg+xml" {
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|e| format!("invalid SVG base64 from plugin: {e}"))?;
        let svg_text = String::from_utf8(decoded)
            .map_err(|e| format!("exported SVG is not valid UTF-8: {e}"))?;
        return Ok(text_content(&svg_text));
    }
    Ok(Value::Array(vec![image_content(data, mime)]))
}

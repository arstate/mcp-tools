use crate::bridge::FigBridge;
use crate::config::{agent_link_status, agent_root, find_binary, CLI_NAME, GUI_NAME};
use crate::focus;
use serde_json::{json, Value};

pub fn tool_definitions() -> Value {
    json!([
        {
            "name": "fig_open",
            "description": "Open a FigCraft design file (.figcraft/.fig/.sketch/.xd/.svg/.png/.json) or create a new blank/template document.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Path inside FigCraft agent folder (omit to create new file)" },
                    "reload": { "type": "boolean" },
                    "variables": { "type": "boolean" },
                    "headless": { "type": "boolean", "default": false },
                    "focus": { "type": "boolean", "default": true }
                }
            }
        },
        {
            "name": "fig_read",
            "description": "Inspect FigCraft document tree, single node, design context for codegen, open documents, or agent folders.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "enum": ["inspect", "node", "context", "docs", "folders"], "default": "inspect" },
                    "id": { "type": "string", "description": "Node ID (for mode=node)" },
                    "ids": { "type": "array", "items": { "type": "string" } },
                    "depth": { "type": "integer" },
                    "allPages": { "type": "boolean" },
                    "document": { "type": "integer" },
                    "headless": { "type": "boolean", "default": false }
                }
            }
        },
        {
            "name": "fig_create",
            "description": "Create FigCraft nodes (frame, rectangle, ellipse, polygon, star, line, arrow, vector, text, section, component, slice, document) with optional nested children or Mermaid diagram.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "type": { "type": "string", "description": "Node type (frame, rectangle, ellipse, text, vector, component, etc.)" },
                    "name": { "type": "string" },
                    "x": { "type": "number" },
                    "y": { "type": "number" },
                    "width": { "type": "number" },
                    "height": { "type": "number" },
                    "parent": { "type": "string" },
                    "text": { "type": "string" },
                    "path": { "type": "string", "description": "SVG path data for vector" },
                    "points": { "type": "array" },
                    "closed": { "type": "boolean" },
                    "props": { "type": "object" },
                    "children": { "type": "array" },
                    "mermaid": { "type": "string", "description": "If set, convert Mermaid diagram to board nodes instead of create_node" },
                    "select": { "type": "boolean" },
                    "document": { "type": "integer" },
                    "headless": { "type": "boolean", "default": false },
                    "focus": { "type": "boolean", "default": false }
                }
            }
        },
        {
            "name": "fig_edit",
            "description": "Modify FigCraft nodes: set properties (fills, strokes, cornerRadius, layoutMode, typography), select IDs, undo/redo, or run batch commands.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ids": { "type": "array", "items": { "type": "string" } },
                    "props": { "type": "object", "description": "Properties to set on ids/selection" },
                    "commands": { "type": "array", "description": "Batch commands [{command, params}]" },
                    "select": { "type": "array", "items": { "type": "string" } },
                    "type_text": { "type": "string" },
                    "undo": { "type": "boolean" },
                    "redo": { "type": "boolean" },
                    "document": { "type": "integer" },
                    "headless": { "type": "boolean", "default": false },
                    "focus": { "type": "boolean", "default": false }
                }
            }
        },
        {
            "name": "fig_export",
            "description": "Export FigCraft frames/nodes/page as PNG, JPG, WebP, SVG, or PDF into the FigCraft agent folder.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "format": { "type": "string", "enum": ["png", "jpg", "webp", "svg", "pdf"] },
                    "ids": { "type": "array", "items": { "type": "string" } },
                    "scale": { "type": "number" },
                    "contentsOnly": { "type": "boolean" },
                    "document": { "type": "integer" },
                    "headless": { "type": "boolean", "default": false }
                }
            }
        },
        {
            "name": "fig_save",
            "description": "Save FigCraft design file (.figcraft) and optionally auto-focus the FigCraft window.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "document": { "type": "integer" },
                    "headless": { "type": "boolean", "default": false },
                    "focus": { "type": "boolean", "default": true }
                }
            }
        },
        {
            "name": "fig_render",
            "description": "Capture screenshot/preview of FigCraft canvas or specific node IDs for visual inspection.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ids": { "type": "array", "items": { "type": "string" } },
                    "scale": { "type": "number" },
                    "maxSize": { "type": "integer" },
                    "document": { "type": "integer" },
                    "headless": { "type": "boolean", "default": false }
                }
            }
        },
        {
            "name": "fig_ui",
            "description": "Drive live FigCraft UI: inspect_ui, pointer, key, or wait_for_changes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["inspect", "pointer", "key", "wait"] },
                    "params": { "type": "object" },
                    "focus": { "type": "boolean", "default": false }
                },
                "required": ["action"]
            }
        },
        {
            "name": "fig_execute",
            "description": "Run any native FigCraft command (e.g. frame.create, shape.rectangle, autoLayout.add, component.create, variable.create, style.create).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "command": { "type": "string" },
                    "params": { "type": "object" },
                    "document": { "type": "integer" },
                    "headless": { "type": "boolean", "default": false },
                    "focus": { "type": "boolean", "default": false }
                },
                "required": ["command"]
            }
        },
        {
            "name": "fig_commands",
            "description": "Search available FigCraft command IDs and parameter docs.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "filter": { "type": "string" },
                    "brief": { "type": "boolean", "default": true }
                }
            }
        },
        {
            "name": "fig_focus",
            "description": "Switch/raise the FigCraft desktop window to the foreground.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "fig_status",
            "description": "Check installed FigCraft CLI/GUI binaries, agent folder, and live window agent-link status.",
            "inputSchema": { "type": "object", "properties": {} }
        }
    ])
}

pub fn dispatch(bridge: &mut FigBridge, name: &str, args: Value) -> Result<Value, String> {
    let headless = args.get("headless").and_then(|v| v.as_bool()).unwrap_or(false);
    let focus_after = args.get("focus").and_then(|v| v.as_bool()).unwrap_or(false);

    let (allow_focus, result) = match name {
        "fig_open" => {
            let res = if let Some(path) = args.get("path").and_then(|v| v.as_str()) {
                let mut p = json!({ "path": path });
                if let Some(r) = args.get("reload") { p["reload"] = r.clone(); }
                if let Some(v) = args.get("variables") { p["variables"] = v.clone(); }
                bridge.call_tool("open_file", p, headless)?
            } else {
                bridge.call_tool("run_command", json!({ "command": "file.new", "params": {} }), headless)?
            };
            let do_focus = args.get("focus").and_then(|v| v.as_bool()).unwrap_or(!headless);
            return finalize_with_focus(res, do_focus);
        }
        "fig_read" => {
            let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("inspect");
            let mut p = json!({});
            for k in ["id", "ids", "depth", "allPages", "document"] {
                if let Some(v) = args.get(k) { p[k] = v.clone(); }
            }
            let res = match mode {
                "node" => bridge.call_tool("get_node", p, headless)?,
                "context" => bridge.call_tool("design_context", p, headless)?,
                "docs" => bridge.call_tool("design_documents", p, headless)?,
                "folders" => bridge.call_tool("agent_folders", json!({}), headless)?,
                _ => bridge.call_tool("inspect_document", p, headless)?,
            };
            (false, res)
        }
        "fig_create" => {
            let res = if let Some(src) = args.get("mermaid").and_then(|v| v.as_str()) {
                let mut p = json!({ "source": src });
                for k in ["x", "y", "document"] {
                    if let Some(v) = args.get(k) { p[k] = v.clone(); }
                }
                bridge.call_tool("mermaid_to_board", p, headless)?
            } else {
                let mut p = json!({
                    "type": args.get("type").and_then(|v| v.as_str()).ok_or("fig_create requires `type` or `mermaid`")?
                });
                for k in ["name", "x", "y", "width", "height", "parent", "text", "path", "points", "closed", "props", "children", "select", "document"] {
                    if let Some(v) = args.get(k) { p[k] = v.clone(); }
                }
                bridge.call_tool("create_node", p, headless)?
            };
            (true, res)
        }
        "fig_edit" => {
            let doc = args.get("document").cloned();
            let mut outputs: Vec<String> = Vec::new();
            if args.get("undo").and_then(|v| v.as_bool()).unwrap_or(false) {
                let mut p = json!({});
                if let Some(d) = &doc { p["document"] = d.clone(); }
                outputs.push(crate::bridge::extract_text(&bridge.call_tool("undo", p, headless)?));
            }
            if args.get("redo").and_then(|v| v.as_bool()).unwrap_or(false) {
                let mut p = json!({});
                if let Some(d) = &doc { p["document"] = d.clone(); }
                outputs.push(crate::bridge::extract_text(&bridge.call_tool("redo", p, headless)?));
            }
            if let Some(sel) = args.get("select") {
                let mut p = json!({ "ids": sel });
                if let Some(d) = &doc { p["document"] = d.clone(); }
                outputs.push(crate::bridge::extract_text(&bridge.call_tool("select", p, headless)?));
            }
            if let Some(props) = args.get("props") {
                let mut p = json!({ "props": props });
                if let Some(ids) = args.get("ids") { p["ids"] = ids.clone(); }
                if let Some(d) = &doc { p["document"] = d.clone(); }
                outputs.push(crate::bridge::extract_text(&bridge.call_tool("set_properties", p, headless)?));
            }
            if let Some(txt) = args.get("type_text").and_then(|v| v.as_str()) {
                let mut p = json!({ "text": txt });
                if let Some(id) = args.get("ids").and_then(|v| v.as_array()).and_then(|a| a.first()) {
                    p["id"] = id.clone();
                }
                outputs.push(crate::bridge::extract_text(&bridge.call_tool("type_text", p, headless)?));
            }
            if let Some(cmds) = args.get("commands") {
                let mut p = json!({ "commands": cmds });
                if let Some(d) = &doc { p["document"] = d.clone(); }
                outputs.push(crate::bridge::extract_text(&bridge.call_tool("batch", p, headless)?));
            }
            if outputs.is_empty() {
                return Err("fig_edit requires props, commands, select, type_text, undo, or redo".into());
            }
            (true, json!({ "content": [{ "type": "text", "text": outputs.join("\n") }] }))
        }
        "fig_export" => {
            let mut p = json!({});
            for k in ["path", "format", "ids", "scale", "contentsOnly", "document"] {
                if let Some(v) = args.get(k) { p[k] = v.clone(); }
            }
            let res = bridge.call_tool("export", p, headless)?;
            (false, res)
        }
        "fig_save" => {
            let mut p = json!({});
            for k in ["path", "document"] {
                if let Some(v) = args.get(k) { p[k] = v.clone(); }
            }
            let res = bridge.call_tool("save_file", p, headless)?;
            let do_focus = args.get("focus").and_then(|v| v.as_bool()).unwrap_or(true);
            return finalize_with_focus(res, do_focus);
        }
        "fig_render" => {
            let mut p = json!({});
            for k in ["ids", "scale", "maxSize", "document"] {
                if let Some(v) = args.get(k) { p[k] = v.clone(); }
            }
            let res = bridge.call_tool("screenshot", p, headless)?;
            (false, res)
        }
        "fig_ui" => {
            let action = args.get("action").and_then(|v| v.as_str()).ok_or("missing action")?;
            let params = args.get("params").cloned().unwrap_or_else(|| json!({}));
            let res = match action {
                "inspect" => bridge.call_tool("inspect_ui", json!({}), false)?,
                "pointer" => bridge.call_tool("pointer", params, false)?,
                "key" => bridge.call_tool("key", params, false)?,
                "wait" => bridge.call_tool("wait_for_changes", params, false)?,
                other => return Err(format!("unknown fig_ui action: {other}")),
            };
            (true, res)
        }
        "fig_execute" => {
            let command = args.get("command").and_then(|v| v.as_str()).ok_or("missing command")?;
            let mut p = json!({
                "command": command,
                "params": args.get("params").cloned().unwrap_or_else(|| json!({}))
            });
            if let Some(d) = args.get("document") { p["document"] = d.clone(); }
            let res = bridge.call_tool("run_command", p, headless)?;
            (true, res)
        }
        "fig_commands" => {
            let mut p = json!({});
            if let Some(f) = args.get("filter") { p["filter"] = f.clone(); }
            if let Some(b) = args.get("brief") { p["brief"] = b.clone(); }
            let res = bridge.call_tool("list_commands", p, true)?;
            (false, res)
        }
        "fig_focus" => {
            let msg = focus::raise()?;
            return Ok(json!({ "content": [{ "type": "text", "text": msg }] }));
        }
        "fig_status" => {
            let payload = json!({
                "gateway": concat!("artcraft-figcraft-mcp ", env!("CARGO_PKG_VERSION")),
                "cli_installed": find_binary(CLI_NAME).map(|p| p.display().to_string()),
                "gui_installed": find_binary(GUI_NAME).map(|p| p.display().to_string()),
                "agent_folder": agent_root().display().to_string(),
                "agent_link": agent_link_status(),
            });
            return Ok(json!({
                "content": [{ "type": "text", "text": serde_json::to_string_pretty(&payload).unwrap_or_default() }]
            }));
        }
        _ => return Err(format!("unknown tool: {name}")),
    };

    if allow_focus && focus_after {
        return finalize_with_focus(result, true);
    }
    Ok(result)
}

fn finalize_with_focus(mut result: Value, do_focus: bool) -> Result<Value, String> {
    if !do_focus {
        return Ok(result);
    }
    let note = match focus::raise() {
        Ok(msg) => format!("[window: {msg}]"),
        Err(err) => format!("[window focus skipped: {err}]"),
    };
    if let Some(arr) = result.get_mut("content").and_then(|c| c.as_array_mut()) {
        arr.push(json!({ "type": "text", "text": note }));
    }
    Ok(result)
}

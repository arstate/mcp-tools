use std::net::IpAddr;

pub const RELAY_ADDR: &str = "127.0.0.1:4395";
pub const RELAY_URL: &str = "ws://127.0.0.1:4395/server";
pub const REPLACED_CODE: u16 = 4001;

pub const SELECTION_CACHE_MS: u64 = 30_000;
pub const CALL_TIMEOUT_MS: u64 = 120_000;
pub const MAX_RESULT_CHARS: usize = 2_000_000;
pub const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024;
pub const MAX_SVG_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_WS_MESSAGE_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_SCALE: f64 = 16.0;
pub const MAX_WILDCARDS: usize = 8;

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// JSON-serialize a value safely for embedding inside JS source (escapes U+2028/U+2029 too).
pub fn js_literal<T: serde::Serialize + ?Sized>(val: &T) -> Result<String, String> {
    let raw = serde_json::to_string(val).map_err(|e| e.to_string())?;
    Ok(raw
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029"))
}

/// Validate and normalize a #rgb / #rrggbb hex string to lowercase 6 digits (no "#").
pub fn normalize_hex(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    let raw = trimmed.strip_prefix('#').unwrap_or(trimmed).to_ascii_lowercase();
    let bytes = raw.as_bytes();
    if bytes.len() == 3 && bytes.iter().all(|b| b.is_ascii_hexdigit()) {
        let mut out = String::with_capacity(6);
        for &b in bytes {
            let c = b as char;
            out.push(c);
            out.push(c);
        }
        return Ok(out);
    }
    if bytes.len() == 6 && bytes.iter().all(|b| b.is_ascii_hexdigit()) {
        return Ok(raw);
    }
    Err(format!("invalid hex color: {input}"))
}

/// Case-insensitive glob regex source where `*` matches `.*`; all other regex chars are literal.
/// Collapses consecutive `*` and caps wildcard count to prevent ReDoS inside Figma's UI thread.
pub fn wildcard_to_regex_source(pattern: &str) -> Result<String, String> {
    let mut collapsed = String::with_capacity(pattern.len());
    let mut prev_star = false;
    let mut stars = 0usize;
    for ch in pattern.chars() {
        if ch == '*' {
            if !prev_star {
                stars += 1;
                if stars > MAX_WILDCARDS {
                    return Err(format!("too many wildcards in pattern (max {MAX_WILDCARDS})"));
                }
                collapsed.push('*');
                prev_star = true;
            }
        } else {
            collapsed.push(ch);
            prev_star = false;
        }
    }
    Ok(collapsed
        .split('*')
        .map(|part| {
            let mut escaped = String::with_capacity(part.len());
            for ch in part.chars() {
                if matches!(
                    ch,
                    '.' | '*' | '+' | '?' | '^' | '$' | '{' | '}' | '(' | ')' | '|' | '[' | ']' | '\\'
                ) {
                    escaped.push('\\');
                }
                escaped.push(ch);
            }
            escaped
        })
        .collect::<Vec<_>>()
        .join(".*"))
}

/// Strict finite number parser matching JS `numOf` in find_nodes.
pub fn parse_finite_number(name: &str, value: &str) -> Result<f64, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("invalid numeric value for {name}: \"{value}\""));
    }
    let n: f64 = trimmed
        .parse()
        .map_err(|_| format!("invalid numeric value for {name}: \"{value}\""))?;
    if !n.is_finite() {
        return Err(format!("invalid numeric value for {name}: \"{value}\""));
    }
    Ok(n)
}

/// Check whether an IP address is private, loopback, link-local, multicast, unspecified,
/// transition (NAT64/6to4/Teredo/IPv4-compat/mapped), documentation, reserved, or CGNAT.
pub fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, c, _] = v4.octets();
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_multicast()
                || v4.is_unspecified()
                || a == 0
                || a >= 240 // reserved Class E
                || (a == 100 && (64..=127).contains(&b)) // CGNAT 100.64.0.0/10
                || (a == 192 && b == 0 && c == 0) // IETF protocol assignments 192.0.0.0/24
                || (a == 192 && b == 88 && c == 99) // 6to4 relay 192.88.99.0/24
                || (a == 198 && (18..=19).contains(&b)) // benchmark 198.18.0.0/15
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_blocked_ip(IpAddr::V4(v4));
            }
            let segs = v6.segments();
            // Deprecated IPv4-compatible (::a.b.c.d) and IPv4-translated (::ffff:0:a.b.c.d) addresses
            if segs[0] == 0
                && segs[1] == 0
                && segs[2] == 0
                && segs[3] == 0
                && ((segs[4] == 0 && segs[5] == 0 && (segs[6] != 0 || segs[7] > 1))
                    || (segs[4] == 0xffff && segs[5] == 0))
            {
                let v4 = std::net::Ipv4Addr::new(
                    (segs[6] >> 8) as u8,
                    segs[6] as u8,
                    (segs[7] >> 8) as u8,
                    segs[7] as u8,
                );
                return is_blocked_ip(IpAddr::V4(v4));
            }
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (segs[0] & 0xfe00) == 0xfc00 // ULA fc00::/7
                || (segs[0] & 0xffc0) == 0xfe80 // link-local fe80::/10
                || (segs[0] == 0x0064 && segs[1] == 0xff9b && segs[2] == 0 && segs[3] == 0 && segs[4] == 0 && segs[5] == 0) // NAT64 64:ff9b::/96
                || (segs[0] == 0x0064 && segs[1] == 0xff9b && segs[2] == 0x0001) // NAT64 local 64:ff9b:1::/48
                || segs[0] == 0x2002 // 6to4 2002::/16
                || (segs[0] == 0x2001 && segs[1] == 0x0000) // Teredo 2001::/32
                || (segs[0] == 0x2001 && segs[1] == 0x0db8) // documentation 2001:db8::/32
                || (segs[0] == 0x0100 && segs[1] == 0 && segs[2] == 0 && segs[3] == 0) // discard 100::/64
        }
    }
}

/// Check whether a URL hostname string is localhost, `.local`, suspicious, or a blocked IP literal.
pub fn is_private_host(hostname: &str) -> bool {
    let raw = hostname.trim();
    if raw.contains('%') || raw.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace()) {
        return true;
    }
    let h = raw
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if h.is_empty() || h == "localhost" || h.ends_with(".localhost") || h.ends_with(".local") {
        return true;
    }
    if let Ok(ip) = h.parse::<IpAddr>() {
        return is_blocked_ip(ip);
    }
    if h.parse::<u128>().is_ok() {
        return true;
    }
    let parts: Vec<&str> = h.split('.').collect();
    if parts.len() <= 4
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_hexdigit() || b == b'x' || b == b'X')
        })
    {
        return match parse_nonstandard_ipv4(&h) {
            Some(ip) => is_blocked_ip(IpAddr::V4(ip)),
            None => true, // reject malformed numeric/hex IP-like hostnames
        };
    }
    false
}

fn parse_nonstandard_ipv4(h: &str) -> Option<std::net::Ipv4Addr> {
    let parts: Vec<&str> = h.split('.').collect();
    if parts.is_empty() || parts.len() > 4 {
        return None;
    }
    let mut vals = Vec::with_capacity(parts.len());
    for p in &parts {
        let v = if let Some(hex) = p.strip_prefix("0x").or_else(|| p.strip_prefix("0X")) {
            u32::from_str_radix(hex, 16).ok()?
        } else if p.starts_with('0') && p.len() > 1 {
            u32::from_str_radix(&p[1..], 8).ok()?
        } else {
            p.parse::<u32>().ok()?
        };
        vals.push(v);
    }
    let raw = match vals.as_slice() {
        [a] => *a,
        [a, b] if *a <= 0xff && *b <= 0xff_ffff => (a << 24) | b,
        [a, b, c] if *a <= 0xff && *b <= 0xff && *c <= 0xffff => (a << 24) | (b << 16) | c,
        [a, b, c, d] if *a <= 0xff && *b <= 0xff && *c <= 0xff && *d <= 0xff => {
            (a << 24) | (b << 16) | (c << 8) | d
        }
        _ => return None,
    };
    Some(std::net::Ipv4Addr::from(raw))
}

/// Truncate string safely on a UTF-8 char boundary to at most `max_chars` Unicode scalar values.
pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    match s.char_indices().nth(max_chars) {
        None => s.to_string(),
        Some((byte_idx, _)) => format!("{}...[truncated]", &s[..byte_idx]),
    }
}

/// Strip optional `data:<mime>;base64,` prefix and ASCII whitespace from a base64 payload.
pub fn clean_base64_input(input: &str) -> String {
    let trimmed = input.trim();
    let stripped = if let Some(rest) = trimmed.strip_prefix("data:") {
        match rest.find(";base64,") {
            Some(idx) if idx > 0 => &rest[idx + ";base64,".len()..],
            _ => trimmed,
        }
    } else {
        trimmed
    };
    stripped.chars().filter(|c| !c.is_whitespace()).collect()
}

pub fn log_stderr(level: &str, msg: &str) {
    let min_rank = match std::env::var("FIGMA_BRIDGE_LOG")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "0" | "off" | "silent" => return,
        "debug" => 0,
        "warn" | "warning" => 2,
        "error" => 3,
        _ => 1, // default: info
    };
    let rank = match level {
        "debug" => 0,
        "info" => 1,
        "warn" => 2,
        "error" => 3,
        _ => 1,
    };
    if rank < min_rank {
        return;
    }
    let line = serde_json::json!({
        "level": level,
        "time": now_ms(),
        "msg": msg,
    });
    eprintln!("{line}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::McpServer;
    use crate::relay;
    use crate::relay_client::RelayClient;
    use futures_util::{SinkExt, StreamExt};
    use serde_json::{json, Value};
    use tokio::net::TcpListener;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    use tokio_tungstenite::tungstenite::http::HeaderValue;
    use tokio_tungstenite::tungstenite::Message;

    #[test]
    fn hex_normalization() {
        assert_eq!(normalize_hex("#fff").unwrap(), "ffffff");
        assert_eq!(normalize_hex("  #0A1b2C  ").unwrap(), "0a1b2c");
        assert_eq!(normalize_hex("abc").unwrap(), "aabbcc");
        assert!(normalize_hex("#12345").is_err());
        assert!(normalize_hex("#zzzzzz").is_err());
        assert!(normalize_hex("").is_err());
    }

    #[test]
    fn wildcard_escaping() {
        assert_eq!(wildcard_to_regex_source("foo***bar").unwrap(), "foo.*bar");
        assert_eq!(wildcard_to_regex_source("a/b+c(d).e").unwrap(), r"a/b\+c\(d\)\.e");
        assert_eq!(wildcard_to_regex_source("a/;evil();//").unwrap(), r"a/;evil\(\);//");
        assert!(wildcard_to_regex_source("a*b*c*d*e*f*g*h*i*j").is_err());
    }

    #[test]
    fn finite_numbers() {
        assert_eq!(parse_finite_number("width", "12.5").unwrap(), 12.5);
        assert!(parse_finite_number("width", "").is_err());
        assert!(parse_finite_number("width", "   ").is_err());
        assert!(parse_finite_number("width", "NaN").is_err());
        assert!(parse_finite_number("width", "inf").is_err());
        assert!(parse_finite_number("width", "Infinity").is_err());
    }

    #[test]
    fn ssrf_host_checks() {
        assert!(is_private_host("localhost"));
        assert!(is_private_host("LOCALHOST."));
        assert!(is_private_host("foo.localhost"));
        assert!(is_private_host("printer.local"));
        assert!(is_private_host("127.0.0.1"));
        assert!(is_private_host("10.0.0.1"));
        assert!(is_private_host("169.254.169.254"));
        assert!(is_private_host("172.16.0.1"));
        assert!(is_private_host("172.31.255.255"));
        assert!(is_private_host("192.168.1.5"));
        assert!(is_private_host("100.64.0.1"));
        assert!(is_private_host("0.0.0.0"));
        assert!(is_private_host("[::1]"));
        assert!(is_private_host("[::ffff:127.0.0.1]"));
        assert!(is_private_host("[::ffff:0:127.0.0.1]"));
        assert!(is_private_host("[::127.0.0.1]"));
        assert!(is_private_host("[64:ff9b::127.0.0.1]"));
        assert!(is_private_host("[2002:7f00:0001::1]"));
        assert!(is_private_host("[2001:db8::1]"));
        assert!(is_private_host("[fc00::1]"));
        assert!(is_private_host("[fe80::1]"));
        assert!(is_private_host("[fe80::1%25eth0]"));
        assert!(is_private_host("192.0.0.1"));
        assert!(is_private_host("240.0.0.1"));
        assert!(is_private_host("2130706433"));
        assert!(is_private_host("0x7f000001"));
        assert!(is_private_host("0x"));
        assert!(is_private_host("0177.0.0.1"));
        assert!(!is_private_host("example.com"));
        assert!(!is_private_host("172.32.0.1"));
        assert!(!is_private_host("8.8.8.8"));
    }

    #[test]
    fn base64_cleanup() {
        assert_eq!(
            clean_base64_input("data:image/png;base64,iVB OR\nw0=="),
            "iVBORw0=="
        );
        assert_eq!(clean_base64_input("  YWJj  "), "YWJj");
    }

    #[test]
    fn utf8_truncation() {
        assert_eq!(truncate_chars("halo✨dunia", 5), "halo✨...[truncated]");
        assert_eq!(truncate_chars("abc", 5), "abc");
    }

    #[tokio::test]
    async fn mcp_initialize_list_and_slim() {
        let full = McpServer {
            relay: RelayClient::with_url("ws://127.0.0.1:1/server".to_string(), false),
            slim: false,
            compact: false,
        };
        let list = full
            .handle(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }))
            .await
            .unwrap();
        let names: Vec<&str> = list["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert_eq!(names.len(), 30, "expected 30 tools, got {:?}", names);

        let slim = McpServer {
            relay: RelayClient::with_url("ws://127.0.0.1:1/server".to_string(), false),
            slim: true,
            compact: true,
        };
        let slim_list = slim
            .handle(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
            .await
            .unwrap();
        assert_eq!(slim_list["result"]["tools"].as_array().unwrap().len(), 11);

        // Unknown tool & invalid JSON-RPC
        let unk = full
            .handle(json!({
                "jsonrpc": "2.0", "id": 3, "method": "tools/call",
                "params": { "name": "nonexistent" }
            }))
            .await
            .unwrap();
        assert_eq!(unk["error"]["code"], -32602);
        let bad = full.handle(json!({ "id": "abc" })).await.unwrap();
        assert_eq!(bad["id"], "abc");
        assert_eq!(bad["error"]["code"], -32600);
        // Notifications return None
        assert!(full
            .handle(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .await
            .is_none());
    }

    #[tokio::test]
    async fn relay_cswsh_selection_replay_and_replace() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = relay::serve_listener(listener).await;
        });

        // 1. CSWSH: browser http origin and Origin: null on /server must be rejected with 403.
        for origin in ["https://evil.example", "null", "file://"] {
            let mut bad_req = format!("ws://{addr}/server").into_client_request().unwrap();
            bad_req
                .headers_mut()
                .insert("Origin", HeaderValue::from_str(origin).unwrap());
            let err = tokio_tungstenite::connect_async(bad_req).await.unwrap_err();
            let err_str = err.to_string();
            assert!(
                err_str.contains("403"),
                "expected 403 for CSWSH /server origin '{origin}', got: {err_str}"
            );
        }
        // /plugin rejects web origins (http/https) but allows Origin: null (Figma Desktop sandbox).
        let mut bad_plugin = format!("ws://{addr}/plugin").into_client_request().unwrap();
        bad_plugin
            .headers_mut()
            .insert("Origin", HeaderValue::from_static("https://evil.example"));
        let err_p = tokio_tungstenite::connect_async(bad_plugin).await.unwrap_err();
        assert!(
            err_p.to_string().contains("403"),
            "expected 403 for CSWSH /plugin origin, got: {err_p}"
        );

        // 2. Connect plugin #1 and push a selectionchange event.
        let (p1, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/plugin"))
            .await
            .unwrap();
        let (mut p1_w, mut p1_r) = p1.split();
        p1_w.send(Message::Text(
            json!({
                "type": "event",
                "name": "selectionchange",
                "nodes": [{ "id": "1:2", "name": "Hero" }],
                "count": 1
            })
            .to_string(),
        ))
        .await
        .unwrap();
        // Send ping to ensure selectionchange was processed before connecting server.
        p1_w.send(Message::Text(json!({ "type": "ping" }).to_string()))
            .await
            .unwrap();
        let pong = p1_r.next().await.unwrap().unwrap().into_text().unwrap();
        assert!(pong.contains("pong"));

        // 3. Connect server client via RelayClient and verify selection replay + roundtrip.
        let client = RelayClient::with_url(format!("ws://{addr}/server"), false);
        client.ensure_relay().await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let cache = client.selection_cache().await.expect("expected selection replay");
        assert_eq!(cache.count, 1);
        assert_eq!(cache.nodes[0]["id"], "1:2");

        // Echo handler for plugin #1
        let c_call = client.clone();
        let call_fut = tokio::spawn(async move {
            c_call.call_plugin("get_node", json!({ "nodeId": "1:2" })).await
        });
        let req_txt = p1_r.next().await.unwrap().unwrap().into_text().unwrap();
        let req_val: Value = serde_json::from_str(&req_txt).unwrap();
        assert_eq!(req_val["method"], "get_node");
        p1_w.send(Message::Text(
            json!({ "id": req_val["id"], "ok": true, "result": { "id": "1:2", "name": "Hero" } })
                .to_string(),
        ))
        .await
        .unwrap();
        let res = call_fut.await.unwrap().unwrap();
        assert_eq!(res["name"], "Hero");

        // 4. Start an in-flight call on plugin #1, then connect plugin #2 -> must reject in-flight.
        let c_call2 = client.clone();
        let call_fut2 = tokio::spawn(async move { c_call2.exec("return 1").await });
        let _ = p1_r.next().await.unwrap().unwrap();
        let (_p2, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/plugin"))
            .await
            .unwrap();
        let err2 = call_fut2.await.unwrap().unwrap_err();
        assert!(
            err2.to_lowercase().contains("replaced"),
            "expected replaced error, got: {err2}"
        );

        server_task.abort();
    }

    #[tokio::test]
    async fn tool_validation_and_security_guards() {
        let srv = McpServer {
            relay: RelayClient::with_url("ws://127.0.0.1:1/server".to_string(), false),
            slim: false,
            compact: false,
        };
        // SSRF block on set_image_fill
        let ssrf = srv
            .handle(json!({
                "jsonrpc": "2.0", "id": 10, "method": "tools/call",
                "params": {
                    "name": "set_image_fill",
                    "arguments": { "node_id": "1:1", "image_url": "http://127.0.0.1:8080/secret.png" }
                }
            }))
            .await
            .unwrap();
        assert_eq!(ssrf["result"]["isError"], true);
        assert!(ssrf["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("blocked private/local host"));

        // Non-.svg extension block on create_svg
        let svg_err = srv
            .handle(json!({
                "jsonrpc": "2.0", "id": 11, "method": "tools/call",
                "params": {
                    "name": "create_svg",
                    "arguments": { "svg_path": "/etc/passwd" }
                }
            }))
            .await
            .unwrap();
        assert_eq!(svg_err["result"]["isError"], true);
        assert!(svg_err["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains(".svg"));

        // find_nodes rejects empty criteria and invalid hex
        let fn_empty = srv
            .handle(json!({
                "jsonrpc": "2.0", "id": 12, "method": "tools/call",
                "params": { "name": "find_nodes", "arguments": {} }
            }))
            .await
            .unwrap();
        assert_eq!(fn_empty["result"]["isError"], true);

        let fn_hex = srv
            .handle(json!({
                "jsonrpc": "2.0", "id": 13, "method": "tools/call",
                "params": { "name": "find_nodes", "arguments": { "color": "#bad" } }
            }))
            .await
            .unwrap();
        assert_eq!(fn_hex["result"]["isError"], true);

        // Non-object arguments rejected with -32602
        let bad_args = srv
            .handle(json!({
                "jsonrpc": "2.0", "id": 14, "method": "tools/call",
                "params": { "name": "get_basic_info", "arguments": ["bad"] }
            }))
            .await
            .unwrap();
        assert_eq!(bad_args["error"]["code"], -32602);

        // Relative svg_path rejected
        let rel_svg = srv
            .handle(json!({
                "jsonrpc": "2.0", "id": 15, "method": "tools/call",
                "params": { "name": "create_svg", "arguments": { "svg_path": "icon.svg" } }
            }))
            .await
            .unwrap();
        assert_eq!(rel_svg["result"]["isError"], true);
        assert!(rel_svg["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("absolute"));

        // Oversized scale rejected on export_node
        let big_scale = srv
            .handle(json!({
                "jsonrpc": "2.0", "id": 16, "method": "tools/call",
                "params": { "name": "export_node", "arguments": { "node_id": "1:1", "scale": 1000 } }
            }))
            .await
            .unwrap();
        assert_eq!(big_scale["result"]["isError"], true);

        // Symlink .svg rejected on Unix
        #[cfg(unix)]
        {
            let tmp = std::env::temp_dir().join("figma-bridge-sym-test.svg");
            let target = std::env::temp_dir().join("figma-bridge-sym-target.txt");
            let _ = std::fs::write(&target, "<svg></svg>");
            let _ = std::fs::remove_file(&tmp);
            std::os::unix::fs::symlink(&target, &tmp).unwrap();
            let sym_res = srv
                .handle(json!({
                    "jsonrpc": "2.0", "id": 17, "method": "tools/call",
                    "params": { "name": "create_svg", "arguments": { "svg_path": tmp.to_string_lossy() } }
                }))
                .await
                .unwrap();
            let _ = std::fs::remove_file(&tmp);
            let _ = std::fs::remove_file(&target);
            assert_eq!(sym_res["result"]["isError"], true);
        }

        // initialize negotiates supported protocol version instead of echoing arbitrary string
        let init_bad = srv
            .handle(json!({
                "jsonrpc": "2.0", "id": 18, "method": "initialize",
                "params": { "protocolVersion": "9999-99-99" }
            }))
            .await
            .unwrap();
        assert_eq!(init_bad["result"]["protocolVersion"], "2025-06-18");

        // Credentials & HTTPS downgrade / invalid URLs rejected
        let cred = srv
            .handle(json!({
                "jsonrpc": "2.0", "id": 19, "method": "tools/call",
                "params": { "name": "set_image_fill", "arguments": { "node_id": "1:1", "image_url": "https://user:pass@example.com/a.png" } }
            }))
            .await
            .unwrap();
        assert_eq!(cred["result"]["isError"], true);
    }

    #[tokio::test]
    async fn full_plugin_tool_roundtrip_get_fill_image_and_find_nodes() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = relay::serve_listener(listener).await;
        });

        let (plugin, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/plugin"))
            .await
            .unwrap();
        let (mut p_w, mut p_r) = plugin.split();

        let fake_plugin_task = tokio::spawn(async move {
            while let Some(Ok(Message::Text(txt))) = p_r.next().await {
                let req: Value = serde_json::from_str(&txt).unwrap();
                let id = req["id"].clone();
                let method = req["method"].as_str().unwrap_or("");
                let result = match method {
                    "execute" => {
                        let code = req["params"]["code"].as_str().unwrap_or("");
                        if code.contains("getImageByHash") {
                            // Verify get_fill_image unwraps { value: ... } shape from nodes.ts
                            json!({ "value": { "data": "iVBORw0KGgo=", "mimeType": "image/png", "size": 8 } })
                        } else if code.contains("new RegExp") {
                            assert!(code.contains(r#"new RegExp("a/;evil\\(\\);//", "i")"#), "bad regex code: {code}");
                            json!({ "matches": [], "page": "P1", "matched": [] })
                        } else if code.contains("node.characters =") {
                            // Verify update_text does NOT clobber mixed fontName when font_name omitted
                            assert!(code.contains("const targetFont = null;"));
                            json!({ "id": "2:1", "characters": "Hi" })
                        } else {
                            json!({ "ok": true })
                        }
                    }
                    "export_node" => json!({ "data": "PHN2Zz48L3N2Zz4=", "mimeType": "image/svg+xml" }),
                    _ => json!({ "ok": true }),
                };
                let _ = p_w
                    .send(Message::Text(
                        json!({ "id": id, "ok": true, "result": result }).to_string(),
                    ))
                    .await;
            }
        });

        let srv = McpServer {
            relay: RelayClient::with_url(format!("ws://{addr}/server"), false),
            slim: false,
            compact: false,
        };

        // get_fill_image unwraps r.value
        let fill = srv
            .handle(json!({
                "jsonrpc": "2.0", "id": 20, "method": "tools/call",
                "params": { "name": "get_fill_image", "arguments": { "node_id": "1:5" } }
            }))
            .await
            .unwrap();
        assert_eq!(fill["result"]["isError"], false);
        assert_eq!(fill["result"]["content"][0]["type"], "image");
        assert_eq!(fill["result"]["content"][0]["data"], "iVBORw0KGgo=");
        assert_eq!(fill["result"]["content"][1]["text"], "size: 8 bytes");

        // find_nodes escapes regex safely and preserves "i" flag
        let fn_res = srv
            .handle(json!({
                "jsonrpc": "2.0", "id": 21, "method": "tools/call",
                "params": { "name": "find_nodes", "arguments": { "text": "a/;evil();//" } }
            }))
            .await
            .unwrap();
        assert_eq!(fn_res["result"]["isError"], false);

        // export_node decodes SVG base64 into UTF-8 text
        let exp = srv
            .handle(json!({
                "jsonrpc": "2.0", "id": 22, "method": "tools/call",
                "params": { "name": "export_node", "arguments": { "node_id": "1:5", "format": "svg" } }
            }))
            .await
            .unwrap();
        assert_eq!(exp["result"]["isError"], false);
        assert_eq!(exp["result"]["content"][0]["text"], "<svg></svg>");

        // update_text without font_name leaves targetFont null
        let ut = srv
            .handle(json!({
                "jsonrpc": "2.0", "id": 23, "method": "tools/call",
                "params": { "name": "update_text", "arguments": { "node_id": "2:1", "characters": "Hi" } }
            }))
            .await
            .unwrap();
        assert_eq!(ut["result"]["isError"], false);

        fake_plugin_task.abort();
        server_task.abort();
    }
}

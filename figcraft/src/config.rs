use std::env;
use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

pub const APP_DISPLAY: &str = "FigCraft";
pub const CLI_NAME: &str = "figcraft-cli";
pub const GUI_NAME: &str = "figcraft";

pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn agent_root() -> PathBuf {
    if let Ok(val) = env::var("ARTCRAFT_FIG_ROOT") {
        if !val.trim().is_empty() {
            let p = PathBuf::from(val);
            let _ = fs::create_dir_all(&p);
            return p;
        }
    }
    let dir = home_dir()
        .join("Documents")
        .join("ArtCraft")
        .join("Agents")
        .join("FigCraft");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn config_dir() -> PathBuf {
    if cfg!(target_os = "macos") {
        home_dir()
            .join("Library")
            .join("Application Support")
            .join(APP_DISPLAY)
    } else if cfg!(target_os = "windows") {
        env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(home_dir)
            .join(APP_DISPLAY)
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".config"))
            .join(APP_DISPLAY)
    }
}

pub fn find_binary(name: &str) -> Option<PathBuf> {
    let exe = if cfg!(windows) && !name.ends_with(".exe") {
        format!("{name}.exe")
    } else {
        name.to_string()
    };

    let local_bin = home_dir().join(".local").join("bin").join(&exe);
    if local_bin.is_file() {
        return Some(local_bin);
    }

    if let Ok(path_var) = env::var("PATH") {
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join(&exe);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    if cfg!(target_os = "macos") {
        let mac_bin = PathBuf::from("/Applications")
            .join("FigCraft.app")
            .join("Contents/MacOS")
            .join(&exe);
        if mac_bin.is_file() {
            return Some(mac_bin);
        }
    }

    if cfg!(target_os = "windows") {
        if let Some(local_app) = env::var_os("LOCALAPPDATA") {
            let win_bin = PathBuf::from(local_app)
                .join("Programs")
                .join("ArtCraft")
                .join("figcraft")
                .join(&exe);
            if win_bin.is_file() {
                return Some(win_bin);
            }
        }
        if let Some(pf) = env::var_os("ProgramFiles") {
            let pf_bin = PathBuf::from(pf)
                .join("ArtCraft")
                .join("figcraft")
                .join(&exe);
            if pf_bin.is_file() {
                return Some(pf_bin);
            }
        }
    }

    None
}

pub fn agent_link_status() -> serde_json::Value {
    let conn = config_dir().join("agent-connection.json");
    if let Ok(raw) = fs::read_to_string(&conn) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
            let port = val.get("port").and_then(|p| p.as_u64()).unwrap_or(0);
            let reachable = if (1..=65535).contains(&port) {
                let addr: SocketAddr = ([127, 0, 0, 1], port as u16).into();
                TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok()
            } else {
                false
            };
            return serde_json::json!({
                "live_window": reachable,
                "stale_connection_file": !reachable,
                "port": val.get("port"),
                "pid": val.get("pid"),
                "app": val.get("app"),
            });
        }
    }
    let ctrl_dir = config_dir().join("control");
    if let Ok(entries) = fs::read_dir(&ctrl_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if let Some(port_str) = name.strip_suffix(".token") {
                if let Ok(port) = port_str.parse::<u16>() {
                    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
                    if TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok() {
                        return serde_json::json!({
                            "live_window": true,
                            "mode": "control",
                            "port": port,
                        });
                    }
                }
            }
        }
    }
    serde_json::json!({ "live_window": false })
}

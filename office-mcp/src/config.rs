use std::env;
use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum App {
    Word,
    Grid,
    Deck,
    Pdf,
}

impl App {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "word" | "wordcraft" => Some(Self::Word),
            "grid" | "gridcraft" | "excel" | "calc" => Some(Self::Grid),
            "deck" | "deckcraft" | "ppt" | "slides" => Some(Self::Deck),
            "pdf" | "pdfcraft" => Some(Self::Pdf),
            _ => None,
        }
    }

    pub fn cli_name(self) -> &'static str {
        match self {
            Self::Word => "wordcraft-cli",
            Self::Grid => "gridcraft-cli",
            Self::Deck => "deckcraft-cli",
            Self::Pdf => "pdfcraft-cli",
        }
    }

    pub fn gui_name(self) -> &'static str {
        match self {
            Self::Word => "wordcraft",
            Self::Grid => "gridcraft",
            Self::Deck => "deckcraft",
            Self::Pdf => "pdfcraft",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Word => "WordCraft",
            Self::Grid => "GridCraft",
            Self::Deck => "DeckCraft",
            Self::Pdf => "PdfCraft",
        }
    }

    pub fn agent_folder_name(self) -> &'static str {
        self.display_name()
    }

    pub fn config_dir_name(self) -> &'static str {
        match self {
            Self::Word => "wordcraft",
            Self::Grid => "gridcraft",
            Self::Deck => "deckcraft",
            Self::Pdf => "pdfcraft",
        }
    }

    pub fn all() -> [Self; 4] {
        [Self::Word, Self::Grid, Self::Deck, Self::Pdf]
    }
}

pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn agent_root(app: App) -> PathBuf {
    let env_key = match app {
        App::Word => "ARTCRAFT_WORD_ROOT",
        App::Grid => "ARTCRAFT_GRID_ROOT",
        App::Deck => "ARTCRAFT_DECK_ROOT",
        App::Pdf => "ARTCRAFT_PDF_ROOT",
    };
    if let Ok(val) = env::var(env_key) {
        if !val.trim().is_empty() {
            return PathBuf::from(val);
        }
    }
    let dir = home_dir()
        .join("Documents")
        .join("ArtCraft")
        .join("Agents")
        .join(app.agent_folder_name());
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn config_dir(app: App) -> PathBuf {
    if cfg!(target_os = "macos") {
        home_dir()
            .join("Library")
            .join("Application Support")
            .join(app.display_name())
    } else if cfg!(target_os = "windows") {
        env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(home_dir)
            .join(app.display_name())
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".config"))
            .join(app.config_dir_name())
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
        let app_dir = match name {
            "wordcraft-cli" | "wordcraft" => "WordCraft.app",
            "gridcraft-cli" | "gridcraft" => "GridCraft.app",
            "deckcraft-cli" | "deckcraft" => "DeckCraft.app",
            "pdfcraft-cli" | "pdfcraft" => "PdfCraft.app",
            _ => "",
        };
        if !app_dir.is_empty() {
            let mac_bin = PathBuf::from("/Applications")
                .join(app_dir)
                .join("Contents/MacOS")
                .join(&exe);
            if mac_bin.is_file() {
                return Some(mac_bin);
            }
        }
    }

    if cfg!(target_os = "windows") {
        let app_folder = match name {
            "wordcraft-cli" | "wordcraft" => "wordcraft",
            "gridcraft-cli" | "gridcraft" => "gridcraft",
            "deckcraft-cli" | "deckcraft" => "deckcraft",
            "pdfcraft-cli" | "pdfcraft" => "pdfcraft",
            "artcraft-launcher" => "artcraft-launcher",
            _ => "",
        };
        if !app_folder.is_empty() {
            if let Some(local_app) = env::var_os("LOCALAPPDATA") {
                let win_bin = PathBuf::from(local_app)
                    .join("Programs")
                    .join("ArtCraft")
                    .join(app_folder)
                    .join(&exe);
                if win_bin.is_file() {
                    return Some(win_bin);
                }
            }
            if let Some(pf) = env::var_os("ProgramFiles") {
                let pf_bin = PathBuf::from(pf)
                    .join("ArtCraft")
                    .join(app_folder)
                    .join(&exe);
                if pf_bin.is_file() {
                    return Some(pf_bin);
                }
            }
        }
    }

    None
}

pub fn agent_link_status(app: App) -> serde_json::Value {
    let conn = config_dir(app).join("agent-connection.json");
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
    serde_json::json!({ "live_window": false })
}

use crate::config::{APP_DISPLAY, GUI_NAME};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static KWIN_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn raise() -> Result<String, String> {
    let title = APP_DISPLAY;
    let proc = GUI_NAME;

    #[cfg(target_os = "macos")]
    {
        let script = format!(r#"tell application "{title}" to activate"#);
        let status = Command::new("osascript")
            .args(["-e", &script])
            .status()
            .map_err(|e| format!("osascript failed: {e}"))?;
        if status.success() {
            return Ok(format!("focused {title} via osascript"));
        }
        return Err(format!("osascript exited with {status}"));
    }

    #[cfg(target_os = "windows")]
    {
        let ps = format!(
            r#"Add-Type -TypeDefinition 'using System;using System.Runtime.InteropServices;public class W{{[DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);[DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int c);}}'; $p=Get-Process -Name '{proc}' -ErrorAction SilentlyContinue | Where-Object {{$_.MainWindowHandle -ne 0}} | Select-Object -First 1; if($p){{[void][W]::ShowWindow($p.MainWindowHandle,9);if([W]::SetForegroundWindow($p.MainWindowHandle)){{'focused'}}else{{'blocked'}}}} else {{'not_running'}}"#
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps])
            .output()
            .map_err(|e| format!("powershell failed: {e}"))?;
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return match text.as_str() {
            "focused" => Ok(format!("focused {title} via Win32")),
            "blocked" => Err(format!("Windows blocked SetForegroundWindow for {title}")),
            _ => Err(format!("{title} window not running")),
        };
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        raise_linux(title, proc)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn raise_linux(title: &str, proc: &str) -> Result<String, String> {
    if let Ok(out) = Command::new("wmctrl").args(["-x", "-a", proc]).output() {
        if out.status.success() {
            return Ok(format!("focused {title} via wmctrl class"));
        }
    }

    if let Ok(out) = Command::new("xdotool")
        .args(["search", "--class", proc, "windowactivate"])
        .output()
    {
        if out.status.success() {
            return Ok(format!("focused {title} via xdotool class"));
        }
    }

    if let Ok(out) = Command::new("hyprctl")
        .args(["dispatch", "focuswindow", &format!("class:(?i){proc}")])
        .output()
    {
        let stdout = String::from_utf8_lossy(&out.stdout);
        if out.status.success() && stdout.trim().eq_ignore_ascii_case("ok") {
            return Ok(format!("focused {title} via hyprctl"));
        }
    }

    if let Ok(out) = Command::new("swaymsg")
        .args([&format!("[app_id=\".*{proc}.*\"] focus")])
        .output()
    {
        let stdout = String::from_utf8_lossy(&out.stdout);
        if out.status.success()
            && (stdout.contains("\"success\":true") || stdout.contains("\"success\": true"))
        {
            return Ok(format!("focused {title} via swaymsg"));
        }
    }

    if try_kwin_focus(title, proc) {
        return Ok(format!("focused {title} via KWin DBus"));
    }

    Err(format!(
        "could not auto-focus {title} (no matching window or Wayland compositor blocked raise; check if {title} is open)"
    ))
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn parse_kwin_script_id(stdout: &str) -> Option<i64> {
    let trimmed = stdout.trim().trim_start_matches('(').trim_end_matches(')');
    let first = trimmed.split(',').next()?.trim();
    let id: i64 = first.parse().ok()?;
    if id > 0 { Some(id) } else { None }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn try_kwin_focus(title: &str, proc: &str) -> bool {
    let seq = KWIN_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let tmp = std::env::temp_dir().join(format!("artcraft-fig-focus-{pid}-{seq}.js"));
    let script_name = format!("artcraft-fig-focus-{pid}-{seq}");
    let js = format!(
        "workspace.windowList().forEach(function(w){{var cap=(w.caption||'');var cls=(w.resourceClass||'').toLowerCase();if(cls.indexOf('{proc}')!==-1||cap.indexOf('{title}')!==-1){{workspace.activeWindow=w;}}}});"
    );
    if std::fs::write(&tmp, js).is_err() {
        return false;
    }
    let script_path = tmp.to_string_lossy().to_string();
    let loaded = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.kde.KWin",
            "--object-path",
            "/Scripting",
            "--method",
            "org.kde.kwin.Scripting.loadScript",
            &script_path,
            &script_name,
        ])
        .output();

    let mut focused = false;
    if let Ok(out) = loaded {
        if out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            if let Some(id) = parse_kwin_script_id(&stdout) {
                let run_res = Command::new("gdbus")
                    .args([
                        "call",
                        "--session",
                        "--dest",
                        "org.kde.KWin",
                        "--object-path",
                        &format!("/Scripting/Script{id}"),
                        "--method",
                        "org.kde.kwin.Script.run",
                    ])
                    .output();
                focused = run_res.map(|r| r.status.success()).unwrap_or(false);
                let _ = Command::new("gdbus")
                    .args([
                        "call",
                        "--session",
                        "--dest",
                        "org.kde.KWin",
                        "--object-path",
                        "/Scripting",
                        "--method",
                        "org.kde.kwin.Scripting.unloadScript",
                        &script_name,
                    ])
                    .output();
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    focused
}

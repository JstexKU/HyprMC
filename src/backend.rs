//! Runtime geometry backend. No configuration files are modified.
use crate::Monitor;
use std::process::Command;

fn nominal_mode(m: &Monitor) -> Result<&str, String> {
    if m.disabled
        || m.name.is_empty()
        || !m
            .name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("Unsupported output".into());
    }
    if !m.scale.is_finite()
        || !(0.5..=4.0).contains(&m.scale)
        || m.transform > 7
        || m.width == 0
        || m.height == 0
        || !m.refresh_rate.is_finite()
        || m.refresh_rate <= 0.0
    {
        return Err("Invalid monitor geometry".into());
    }
    let supported = m.available_modes.iter().find(|mode| {
        let Some((size, hz)) = mode.split_once('@') else {
            return false;
        };
        size == format!("{}x{}", m.width, m.height)
            && hz
                .trim_end_matches("Hz")
                .parse::<f64>()
                .is_ok_and(|v| (v - m.refresh_rate).abs() < 0.02)
    });
    Ok(supported
        .ok_or("Mode not advertised by output")?
        .trim_end_matches("Hz"))
}

pub(crate) fn lua_rule(m: &Monitor) -> Result<String, String> {
    let nominal = nominal_mode(m)?;
    Ok(format!("hl.monitor({{output = \"{}\", mode = \"{}\", position = \"{}x{}\", scale = {}, transform = {}}})",
        m.name,nominal,m.x,m.y,m.scale,m.transform))
}

pub(crate) fn snapshot() -> Result<Vec<Monitor>, String> {
    let output = Command::new("hyprctl")
        .args(["monitors", "all", "-j"])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}

// Run a bounded IPC request; a hung client must not block rollback indefinitely.
fn eval(rule: &str) -> Result<(), String> {
    let output = Command::new("timeout")
        .args(["--kill-after=1s", "3s", "hyprctl", "eval", rule])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() || String::from_utf8_lossy(&output.stdout).trim() != "ok" {
        return Err(format!(
            "IPC failed: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

pub(crate) fn test_position(name: &str, x: i32, y: i32) -> Result<(), String> {
    let mut monitors = snapshot()?;
    let m = monitors
        .iter_mut()
        .find(|m| m.name == name)
        .ok_or("Unknown output")?;
    let original = lua_rule(m)?;
    m.x = x;
    m.y = y;
    let proposed = lua_rule(m)?;
    // The worker owns both application and restoration, not the GUI.
    let status = Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .args(["position-worker", &original, &proposed])
        .stdin(std::process::Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    println!(
        "Temporary position test started (PID {}). Automatic restoration after 15 seconds.",
        status.id()
    );
    Ok(())
}

pub(crate) fn position_worker(original: &str, proposed: &str) -> Result<(), String> {
    let applied = eval(proposed);
    if applied.is_ok() {
        std::thread::sleep(std::time::Duration::from_secs(15));
    }
    let restored = eval(original);
    if let Err(e) = restored {
        return Err(format!("ROLLBACK FAILED: {e}"));
    }
    applied
}

#[cfg(test)]
mod tests {
    use super::*;
    fn monitor() -> Monitor {
        serde_json::from_str(r#"{"name":"DP-2","description":"Test","width":1920,"height":1080,"x":2560,"y":-480,"scale":1,"transform":3,"refreshRate":164.996,"availableModes":["1920x1080@165.00Hz"],"disabled":false}"#).unwrap()
    }
    #[test]
    fn portrait_rule() {
        let rule = lua_rule(&monitor()).unwrap();
        assert!(rule.contains("2560x-480"));
        assert!(rule.contains("transform = 3"));
    }
    #[test]
    fn reject_invalid_mode_and_output() {
        let mut m = monitor();
        m.refresh_rate = 999.0;
        assert!(lua_rule(&m).is_err());
        m.refresh_rate = 165.0;
        m.name = "bad\"name".into();
        assert!(lua_rule(&m).is_err());
    }
}

// Worker owns the transaction; EOF (including GUI crash) means revert.
pub(crate) fn transaction_worker() -> Result<(), String> {
    use std::io::Write;
    let mut payload = String::new();
    if std::io::stdin()
        .read_line(&mut payload)
        .map_err(|e| e.to_string())?
        == 0
    {
        return Err("Missing transaction".into());
    }
    let desired: Vec<Monitor> = serde_json::from_str(&payload).map_err(|e| e.to_string())?;
    let conflicts = conflicting_managers();
    if !conflicts.is_empty() {
        return Err(format!(
            "Conflicting display manager running: {}",
            conflicts.join(", ")
        ));
    }
    let live = snapshot()?;
    let mut rules = Vec::new();
    for m in desired.iter().filter(|m| !m.disabled) {
        let old = live
            .iter()
            .find(|o| o.name == m.name && o.description == m.description && !o.disabled)
            .ok_or("Output changed")?;
        if (old.x, old.y, old.width, old.height, old.transform)
            == (m.x, m.y, m.width, m.height, m.transform)
            && (old.scale - m.scale).abs() < 0.001
            && (old.refresh_rate - m.refresh_rate).abs() < 0.02
        {
            continue;
        }
        let mut candidate: Monitor =
            serde_json::from_str(&serde_json::to_string(m).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        candidate.available_modes = old.available_modes.clone();
        rules.push((lua_rule(old)?, lua_rule(&candidate)?));
    }
    if rules.is_empty() {
        return Ok(());
    }
    let mut applied = Ok(());
    for (_, new) in &rules {
        if let Err(e) = eval(new) {
            applied = Err(e);
            break;
        }
    }
    if applied.is_ok() {
        std::thread::sleep(std::time::Duration::from_millis(300));
        applied = verify_geometry(&desired);
    }
    let keep = if applied.is_ok() {
        println!("READY");
        let _ = std::io::stdout().flush();
        let (tx, rx) = std::sync::mpsc::channel();
        // Read confirmation on a separate thread so the deadline is independent.
        std::thread::spawn(move || {
            let mut line = String::new();
            let _ = std::io::stdin().read_line(&mut line);
            let _ = tx.send(line.trim() == "KEEP");
        });
        rx.recv_timeout(std::time::Duration::from_secs(15))
            .unwrap_or(false)
    } else {
        false
    };
    if keep {
        applied = verify_geometry(&desired);
    }
    if !keep || applied.is_err() {
        let mut errors = Vec::new();
        for (old, _) in rules.iter().rev() {
            if let Err(e) = eval(old) {
                errors.push(e);
            }
        }
        if !errors.is_empty() {
            return Err(format!("ROLLBACK FAILED: {}", errors.join("; ")));
        }
    }
    applied?;
    println!("{}", if keep { "KEPT" } else { "REVERTED" });
    Ok(())
}

pub(crate) fn conflicting_managers() -> Vec<String> {
    let mut found = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().parse::<u32>().is_err() {
                continue;
            }
            let Ok(comm) = std::fs::read_to_string(entry.path().join("comm")) else {
                continue;
            };
            let name = comm.trim();
            if !matches!(name, "hyprmoncfgd" | "kanshi" | "way-displays") {
                continue;
            }
            let Ok(status) = std::fs::read_to_string(entry.path().join("status")) else {
                continue;
            };
            if status
                .lines()
                .find(|l| l.starts_with("State:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .is_some_and(|s| matches!(s, "T" | "t" | "Z" | "X"))
            {
                continue;
            }
            if !found.iter().any(|n| n == name) {
                found.push(name.to_owned());
            }
        }
    }
    found.sort();
    found
}

fn verify_geometry(desired: &[Monitor]) -> Result<(), String> {
    let actual = snapshot()?;
    for m in desired.iter().filter(|m| !m.disabled) {
        let a = actual
            .iter()
            .find(|a| a.name == m.name && a.description == m.description && !a.disabled)
            .ok_or_else(|| format!("Output disappeared: {}", m.name))?;
        if (a.x, a.y, a.width, a.height, a.transform) != (m.x, m.y, m.width, m.height, m.transform)
            || (a.scale - m.scale).abs() >= 0.001
            || (a.refresh_rate - m.refresh_rate).abs() >= 0.02
        {
            return Err(format!(
                "Geometry mismatch on {}: requested {}x{} at {},{}; actual {}x{} at {},{}",
                m.name, m.width, m.height, m.x, m.y, a.width, a.height, a.x, a.y
            ));
        }
    }
    Ok(())
}

pub(crate) fn render_config(monitors: &[Monitor], format: &str) -> Result<String, String> {
    if !matches!(format, "lua" | "conf") {
        return Err("Expected lua or conf".into());
    }
    let mut out = String::from("--");
    if format == "conf" {
        out = "#".into();
    }
    out.push_str(" HyprMC generated geometry preview; review before importing.\n");
    for m in monitors.iter().filter(|m| !m.disabled) {
        let mode = nominal_mode(m)?;
        let rule = if format == "lua" {
            lua_rule(m)?
        } else {
            format!(
                "monitor = {}, {}, {}x{}, {}, transform, {}",
                m.name, mode, m.x, m.y, m.scale, m.transform
            )
        };
        out.push_str(&rule);
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod export_tests {
    use super::*;
    #[test]
    fn export_portrait() {
        let m:Monitor=serde_json::from_str(r#"{"name":"DP-2","description":"Test","width":1920,"height":1080,"x":2560,"y":-480,"scale":1,"transform":3,"refreshRate":164.996,"availableModes":["1920x1080@165.00Hz"],"disabled":false}"#).unwrap();
        let monitors = vec![m];
        assert!(render_config(&monitors, "lua")
            .unwrap()
            .contains("transform = 3"));
        assert!(render_config(&monitors, "conf")
            .unwrap()
            .contains("monitor = DP-2, 1920x1080@165.00, 2560x-480, 1, transform, 3"));
        assert!(render_config(&monitors, "invalid").is_err());
    }
}

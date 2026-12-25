//! Runtime geometry backend. No configuration files are modified.
use crate::Monitor;
use std::process::Command;

pub(crate) fn lua_rule(m: &Monitor) -> Result<String, String> {
    if m.disabled || m.name.is_empty() || !m.name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return Err("Unsupported output".into());
    }
    if !m.scale.is_finite() || !(0.5..=4.0).contains(&m.scale) || m.transform > 7 || m.width == 0 || m.height == 0 || !m.refresh_rate.is_finite() || m.refresh_rate <= 0.0 {
        return Err("Invalid monitor geometry".into());
    }
    let supported = m.available_modes.iter().any(|mode| {
        let Some((size, hz)) = mode.split_once('@') else { return false; };
        size == format!("{}x{}", m.width, m.height) &&
            hz.trim_end_matches("Hz").parse::<f64>().is_ok_and(|v| (v-m.refresh_rate).abs()<0.02)
    });
    if !supported { return Err("Mode not advertised by output".into()); }
    Ok(format!("hl.monitor({{output = \"{}\", mode = \"{}x{}@{:.3}\", position = \"{}x{}\", scale = {}, transform = {}}})",
        m.name,m.width,m.height,m.refresh_rate,m.x,m.y,m.scale,m.transform))
}

pub(crate) fn snapshot() -> Result<Vec<Monitor>, String> {
    let output=Command::new("hyprctl").args(["monitors","all","-j"]).output().map_err(|e|e.to_string())?;
    if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).into_owned()); }
    serde_json::from_slice(&output.stdout).map_err(|e|e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn monitor() -> Monitor {
        serde_json::from_str(r#"{"name":"DP-2","description":"Test","width":1920,"height":1080,"x":2560,"y":-480,"scale":1,"transform":3,"refreshRate":164.996,"availableModes":["1920x1080@165.00Hz"],"disabled":false}"#).unwrap()
    }
    #[test]
    fn portrait_rule() {
        let rule=lua_rule(&monitor()).unwrap();
        assert!(rule.contains("2560x-480"));
        assert!(rule.contains("transform = 3"));
    }
    #[test]
    fn reject_invalid_mode_and_output() {
        let mut m=monitor();
        m.refresh_rate=999.0;
        assert!(lua_rule(&m).is_err());
        m.refresh_rate=165.0;
        m.name="bad\"name".into();
        assert!(lua_rule(&m).is_err());
    }
}

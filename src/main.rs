mod backend;
mod backup;
mod config;
mod gui;
mod resolver;
use serde::Deserialize;

#[derive(Debug, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Monitor {
    name: String,
    description: String,
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    scale: f64,
    transform: u8,
    refresh_rate: f64,
    available_modes: Vec<String>,
    disabled: bool,
}
impl Monitor {
    fn logical_size(&self) -> (f64, f64) {
        let (w, h) = if self.transform % 2 == 1 {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        };
        (w as f64 / self.scale, h as f64 / self.scale)
    }
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cli: Vec<String> = std::env::args().collect();
    if cli.get(1).map(String::as_str) == Some("position-worker") {
        if cli.len() != 4 {
            return Err("Invalid worker arguments".into());
        }
        return Ok(backend::position_worker(&cli[2], &cli[3])?);
    }
    if cli.get(1).map(String::as_str) == Some("test-position") {
        if cli.len() != 5 {
            return Err("Usage: hyprmc test-position OUTPUT X Y".into());
        }
        return Ok(backend::test_position(
            &cli[2],
            cli[3].parse()?,
            cli[4].parse()?,
        )?);
    }
    if cli.get(1).map(String::as_str) == Some("transaction-worker") {
        return Ok(backend::transaction_worker()?);
    }
    match cli.get(1).map(String::as_str) {
        Some("resolve-config") => {
            let d = resolver::discover()?;
            println!(
                "PID: {}\nProvider: {}\nRoot candidate: {}",
                d.pid,
                d.provider,
                d.root.display()
            );
            for p in &d.modules {
                println!("Loaded module candidate: {}", p.display());
            }
            for w in &d.warnings {
                println!("Warning: {w}");
            }
            for l in d.report()? {
                if l.starts_with("Monitor rule:")
                    || l.starts_with("Unresolved")
                    || l.starts_with("Manual inspection")
                    || l.starts_with("Repeated reference")
                {
                    println!("{l}");
                }
            }
            return Ok(());
        }
        Some("backup-restore") => {
            if cli.len() != 4 || cli[3] != "--yes" {
                return Err("Usage: hyprmc backup-restore FILENAME --yes".into());
            }
            println!("Safety backup: {}", backup::restore(&cli[2])?.display());
            return Ok(());
        }
        Some("backup-archive") => {
            if cli.len() != 3 {
                return Err("Usage: hyprmc backup-archive ROOT_CONFIG".into());
            }
            println!(
                "{}",
                backup::archive_config(std::path::Path::new(&cli[2]))?.display()
            );
            return Ok(());
        }
        Some("backup-create") => {
            if cli.len() != 3 {
                return Err("Usage: hyprmc backup-create FILE".into());
            }
            println!(
                "{}",
                backup::create(std::path::Path::new(&cli[2]))?.display()
            );
            return Ok(());
        }
        Some("backup-list") => {
            for p in backup::list()? {
                println!("{}", p.display());
            }
            return Ok(());
        }
        Some("backup-delete") => {
            if cli.len() != 4 || cli[3] != "--yes" {
                return Err("Usage: hyprmc backup-delete FILENAME --yes".into());
            }
            backup::delete(&cli[2])?;
            return Ok(());
        }
        _ => {}
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new("inspect")) {
        let path = args.next().ok_or("Usage: hyprmc inspect <config-file>")?;
        for line in config::inspect(std::path::Path::new(&path))? {
            println!("{line}");
        }
        return Ok(());
    }
    let monitors = backend::snapshot()?;
    if cli.get(1).map(String::as_str) == Some("preview-config") {
        if cli.len() != 3 {
            return Err("Usage: hyprmc preview-config lua|conf".into());
        }
        print!("{}", backend::render_config(&monitors, &cli[2])?);
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("preview-rules") {
        for m in monitors.iter().filter(|m| !m.disabled) {
            println!("{}", backend::lua_rule(m)?);
        }
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("gui") {
        gui::launch(monitors);
        return Ok(());
    }
    for m in monitors {
        let (w, h) = m.logical_size();
        println!("{} — {}: {}x{} @ {:.3} Hz; position {},{}; logical {:.0}x{:.0}; transform {}; disabled {}", m.name,m.description,m.width,m.height,m.refresh_rate,m.x,m.y,w,h,m.transform,m.disabled);
        println!("  Modes: {}", m.available_modes.join(", "));
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("HyprMC: {e}");
        std::process::exit(1);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portrait_geometry() {
        let m: Monitor = serde_json::from_str(r#"{"name":"DP-2","description":"Test","width":1920,"height":1080,"x":2560,"y":-480,"scale":1,"transform":3,"refreshRate":164.996,"availableModes":[],"disabled":false}"#).unwrap();
        assert_eq!(m.logical_size(), (1080.0, 1920.0));
    }
}

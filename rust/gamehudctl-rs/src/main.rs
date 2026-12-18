use serde::Serialize;
use serde_json::{Map, Value};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(windows)]
#[link(name = "shell32")]
unsafe extern "system" {
    fn IsUserAnAdmin() -> i32;
}

#[derive(Clone, Debug)]
struct Args {
    command: String,
    json: bool,
}

#[derive(Serialize)]
struct StatusOut {
    connected: bool,
    reconnecting: bool,
    message: String,
    last_change: Value,
    age_s: Option<f64>,
}

#[derive(Serialize)]
struct PowerRow {
    label: String,
    value: Value,
    unit: String,
    status: String,
    source: String,
    age_s: Option<f64>,
}

#[derive(Serialize)]
struct DiagOut {
    ts: Value,
    age_s: Option<f64>,
    provider: String,
    power: Vec<PowerRow>,
    errors: Vec<Value>,
}

#[derive(Serialize, Clone)]
struct Check {
    name: &'static str,
    ok: bool,
    detail: String,
}

#[derive(Serialize)]
struct DoctorOut {
    python: String,
    platform: String,
    base_dir: String,
    config: Map<String, Value>,
    status: StatusOut,
    diag: DiagOut,
    checks: Vec<Check>,
    log_tail: Vec<String>,
}

fn main() {
    let code = match parse_args(env::args().skip(1).collect()) {
        Ok(args) => run(args),
        Err(msg) => {
            eprintln!("{msg}");
            2
        }
    };
    std::process::exit(code);
}

fn parse_args(args: Vec<String>) -> Result<Args, String> {
    let mut command: Option<String> = None;
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "status" | "sensors" | "doctor" => {
                if command.is_some() {
                    return Err("Demasiados comandos".to_string());
                }
                command = Some(arg);
            }
            "--json" => json = true,
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            _ => return Err(format!("Argumento no reconocido: {arg}")),
        }
    }
    Ok(Args {
        command: command.ok_or_else(|| "Falta comando: status, sensors o doctor".to_string())?,
        json,
    })
}

fn print_help() {
    println!("Diagnostico de GameHUD sin administrador");
    println!();
    println!("Uso:");
    println!("  gamehudctl status [--json]");
    println!("  gamehudctl sensors [--json]");
    println!("  gamehudctl doctor [--json]");
}

fn run(args: Args) -> i32 {
    let base = base_dir();
    match args.command.as_str() {
        "status" => cmd_status(&base, args.json),
        "sensors" => cmd_sensors(&base, args.json),
        "doctor" => cmd_doctor(&base, args.json),
        _ => 2,
    }
}

fn base_dir() -> PathBuf {
    let here = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let install = install_dir();
    let explicit = env::var("GAMEHUD_HOME").ok().filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(ref e) = explicit { candidates.push(e.clone()); }
    candidates.push(here);
    candidates.push(install.clone());
    for cand in &candidates {
        if cand.join("connection_status.json").is_file() { return cand.clone(); }
    }
    candidates.first().cloned().unwrap_or(install)
}

fn install_dir() -> PathBuf {
    // Match Python: INSTALL_DIR uses GAMEHUD_HOME when set.
    if let Ok(v) = env::var("GAMEHUD_HOME") {
        if !v.is_empty() { return PathBuf::from(v); }
    }
    let home = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("AppData").join("Local").join("Programs").join("Turing System Monitor")
}

fn read_json(path: &Path) -> Map<String, Value> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return Map::new(),
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

fn age(ts: Option<&Value>) -> Option<f64> {
    let ts = match ts {
        Some(Value::Number(n)) => n.as_f64()?,
        Some(Value::String(s)) => s.parse::<f64>().ok()?,
        _ => return None,
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs_f64();
    Some((now - ts).max(0.0))
}

fn status(base: &Path) -> StatusOut {
    let data = read_json(&base.join("connection_status.json"));
    let message = data
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("Sin estado")
        .to_string();
    StatusOut {
        connected: data.get("connected").and_then(|v| v.as_bool()).unwrap_or(false),
        reconnecting: data
            .get("reconnecting")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        message,
        last_change: data.get("last_change").cloned().unwrap_or(Value::Null),
        age_s: age(data.get("last_change")),
    }
}

fn diag(base: &Path) -> DiagOut {
    let data = read_json(&base.join("gamehud_diag.json"));
    let rows = match data.get("power") {
        Some(Value::Array(items)) => items,
        _ => &Vec::new(),
    };
    let mut clean = Vec::new();
    for row in rows {
        let Some(obj) = row.as_object() else { continue };
        let age_s = obj.get("age_s").and_then(as_f64_value);
        clean.push(PowerRow {
            label: obj.get("label").and_then(|v| v.as_str()).unwrap_or("?").to_string(),
            value: obj.get("value").cloned().unwrap_or(Value::Null),
            unit: obj.get("unit").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            status: obj
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("SIN DATOS")
                .to_string(),
            source: obj.get("source").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            age_s,
        });
    }
    let errors = match data.get("errors") {
        Some(Value::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    DiagOut {
        ts: data.get("ts").cloned().unwrap_or(Value::Null),
        age_s: age(data.get("ts")),
        provider: data
            .get("provider")
            .and_then(|v| v.as_str())
            .unwrap_or("desconocido")
            .to_string(),
        power: clean,
        errors,
    }
}

fn as_f64_value(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.parse::<f64>().ok(),
        _ => None,
    }
}

fn config(base: &Path) -> Map<String, Value> {
    let mut out = Map::new();
    let text = match fs::read_to_string(base.join("config.yaml")) {
        Ok(t) => t,
        Err(_) => return out,
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || !line.contains(':') {
            continue;
        }
        let mut parts = line.splitn(2, ':');
        let key = parts.next().unwrap_or("").trim().to_lowercase();
        let value = parts.next().unwrap_or("").trim().trim_matches('"').trim_matches('\'');
        out.insert(key, Value::String(value.to_string()));
    }
    out
}

fn is_admin() -> bool {
    #[cfg(windows)]
    unsafe {
        return IsUserAnAdmin() != 0;
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn log_tail(base: &Path, n: usize) -> Vec<String> {
    let text = match fs::read_to_string(base.join("log.log")) {
        Ok(t) => t,
        Err(_) => return Vec::new(),
    };
    let mut lines: Vec<String> = text
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect();
    if lines.len() > n {
        lines = lines.split_off(lines.len() - n);
    }
    lines
}

fn checks(status: &StatusOut, diag: &DiagOut, _cfg: &Map<String, Value>, base: &Path) -> Vec<Check> {
    let size = fs::metadata(base.join("log.log")).ok().map(|m| m.len());
    vec![
        Check {
            name: "estado",
            ok: !status.message.is_empty(),
            detail: status.message.clone(),
        },
        Check {
            name: "conexion",
            ok: status.connected,
            detail: status.message.clone(),
        },
        Check {
            name: "diagnostico",
            ok: diag.age_s.map(|a| a < 30.0).unwrap_or(false),
            detail: match diag.age_s {
                Some(a) => format!("hace {:.0}s", a),
                None => "sin datos".to_string(),
            },
        },
        Check {
            name: "power",
            ok: diag.power.len() >= 5,
            detail: format!("{} de 5 filas", diag.power.len()),
        },
        Check {
            name: "administrador",
            ok: is_admin(),
            detail: if is_admin() {
                "sí".to_string()
            } else {
                "no (el CLI no lo necesita)".to_string()
            },
        },
        Check {
            name: "log",
            ok: size.map(|s| s < 512 * 1024).unwrap_or(false),
            detail: match size {
                Some(s) => format!("{:.0} KB", s as f64 / 1024.0),
                None => "sin log".to_string(),
            },
        },
    ]
}

fn print_json<T: Serialize>(value: &T) {
    let mut out = io::stdout();
    let _ = serde_json::to_writer_pretty(&mut out, value);
    let _ = out.write_all(b"\n");
}

fn cmd_status(base: &Path, json: bool) -> i32 {
    let data = status(base);
    if json {
        print_json(&data);
        return if data.connected { 0 } else { 1 };
    }
    println!("Conexion : {}", data.message);
    println!("Conectado: {}", if data.connected { "si" } else { "no" });
    println!("Reconexion: {}", if data.reconnecting { "si" } else { "no" });
    if let Some(age_s) = data.age_s {
        println!("Ultimo cambio: hace {:.0}s", age_s);
    }
    if data.connected { 0 } else { 1 }
}

fn cmd_sensors(base: &Path, json: bool) -> i32 {
    let data = diag(base);
    if json {
        print_json(&data);
        return if data.power.is_empty() { 1 } else { 0 };
    }
    if data.power.is_empty() {
        println!("Sin diagnostico de sensores. El monitor debe estar ejecutandose.");
        return 1;
    }
    if let Some(age_s) = data.age_s {
        println!("Proveedor: {} (hace {:.0}s)", data.provider, age_s);
    }
    println!("{:<9} {:>10} {:>4} {:<10} {:<22}", "FILA", "VALOR", "UD", "ESTADO", "SENSOR");
    for row in &data.power {
        let text = match row.value.as_f64() {
            Some(v) => format!("{:.3}", v),
            None => "-".to_string(),
        };
        println!(
            "{:<9} {:>10} {:>4} {:<10} {:<22}",
            truncate(&row.label, 9),
            text,
            truncate(&row.unit, 4),
            truncate(&row.status, 10),
            truncate(&row.source, 22)
        );
    }
    0
}

fn cmd_doctor(base: &Path, json: bool) -> i32 {
    let status = status(base);
    let diag = diag(base);
    let cfg = config(base);
    let checks = checks(&status, &diag, &cfg, base);
    let tail = log_tail(base, 12);

    let mut config_out = Map::new();
    for key in ["revision", "com_port", "theme", "hw_sensors"] {
        let v = cfg.get(key).cloned().unwrap_or(Value::Null);
        config_out.insert(key.to_string(), v);
    }

    let diagnostics = DoctorOut {
        python: "n/a (rust)".to_string(),
        platform: platform_string(),
        base_dir: base.display().to_string(),
        config: config_out,
        status,
        diag,
        checks: checks.clone(),
        log_tail: tail.clone(),
    };

    if json {
        print_json(&diagnostics);
        return 0;
    }

    println!("gamehud doctor - {}", diagnostics.platform);
    println!("Directorio: {}", diagnostics.base_dir);
    let cfgtext: Vec<String> = diagnostics
        .config
        .iter()
        .filter_map(|(k, v)| v.as_str().map(|s| format!("{}={}", k, s)))
        .collect();
    println!("Config: {}", if cfgtext.is_empty() { "sin config.yaml".to_string() } else { cfgtext.join(", ") });
    println!("Comprobaciones:");
    for check in &diagnostics.checks {
        println!(
            "  [{}] {:<14} {}",
            if check.ok { "OK" } else { "!!" },
            check.name,
            check.detail
        );
    }
    println!("Sensores:");
    for row in &diagnostics.diag.power {
        println!("  {:<9} {:<10} {}", truncate(&row.label, 9), truncate(&row.status, 10), truncate(&row.source, 40));
    }
    if !diagnostics.diag.errors.is_empty() {
        println!("Errores:");
        for err in diagnostics.diag.errors.iter().take(5) {
            println!("  {}", truncate(&err.to_string(), 160));
        }
    }
    println!("Ultimas lineas del log:");
    for line in &diagnostics.log_tail {
        println!("  {}", truncate(line, 160));
    }

    let ok = diagnostics
        .checks
        .iter()
        .filter(|c| c.name != "administrador")
        .all(|c| c.ok);
    if ok { 0 } else { 1 }
}

fn truncate(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

fn platform_string() -> String {
    let os = env::consts::OS;
    let arch = env::consts::ARCH;
    let family = env::consts::FAMILY;
    format!("{os}-{arch}-{family}")
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, exit};

#[derive(Serialize)]
struct PowerRow { label: String, value: Option<f64>, unit: String, status: String }
#[derive(Serialize)]
struct DumpSensors { demo: bool, power: Vec<PowerRow> }

fn print_help() {
    println!("usage: gamehud-app [-h] [-t THEME_SCREENSHOTS] [--demo] [--snapshot PATH] [--dump-sensors]");
    println!();
    println!("Turing System Monitor (Rust front door)");
    println!();
    println!("Native: --help, --dump-sensors. Demo snapshot renders GameHUD natively when assets found; other modes delegate to legacy Python main.");
}

fn exe_dir() -> PathBuf {
    env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

fn find_python_main() -> Option<(String, Vec<String>)> {
    let python = env::var("GAMEHUD_PYTHON").unwrap_or_else(|_| "python".to_string());
    if let Ok(v) = env::var("GAMEHUD_MAIN_PY") { if !v.is_empty() { return Some((python, vec![v])); } }
    let dir = exe_dir();
    let cand = dir.join("main.py");
    if cand.is_file() { return Some((python, vec![cand.to_string_lossy().to_string()])); }
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let cand = cwd.join("main.py");
    if cand.is_file() { return Some((python, vec![cand.to_string_lossy().to_string()])); }
    None
}

fn find_legacy_exe() -> Option<String> {
    if let Ok(v) = env::var("GAMEHUD_LEGACY_MAIN") { if !v.is_empty() { return Some(v); } }
    let dir = exe_dir();
    for name in ["main_legacy.exe", "main-python.exe", "main_original.exe"] {
        let cand = dir.join(name);
        if cand.is_file() { return Some(cand.to_string_lossy().to_string()); }
    }
    None
}

fn find_legacy(prefer_python: bool) -> (String, Vec<String>) {
    if prefer_python {
        if let Some(p) = find_python_main() { return p; }
        if let Some(exe) = find_legacy_exe() { return (exe, vec![]); }
    } else {
        if let Some(exe) = find_legacy_exe() { return (exe, vec![]); }
        if let Some(p) = find_python_main() { return p; }
    }
    let python = env::var("GAMEHUD_PYTHON").unwrap_or_else(|_| "python".to_string());
    let main_py = env::var("GAMEHUD_MAIN_PY").unwrap_or_else(|_| "main.py".to_string());
    (python, vec![main_py])
}

fn arg_value(args: &[String], name: &str) -> Option<String> {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == name { return it.next().cloned(); }
    }
    None
}

fn find_theme_dir() -> Option<PathBuf> {
    // explicit
    if let Ok(v) = env::var("GAMEHUD_THEME_DIR") { let p=PathBuf::from(v); if p.join("theme.yaml").is_file() { return Some(p); } }
    let dir = exe_dir();
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let theme_name = env::var("GAMEHUD_THEME").unwrap_or_else(|_| "GameHUD".to_string());
    for base in [&dir, &cwd] {
        for rel in [format!("res/themes/{theme_name}"), format!("themes/{theme_name}"), "res/themes/GameHUD".into(), "themes/GameHUD".into()] {
            let p = base.join(rel);
            if p.join("theme.yaml").is_file() { return Some(p); }
        }
    }
    None
}

fn find_res_dir(theme_dir: &Path) -> PathBuf {
    // theme_dir is .../res/themes/GameHUD or .../themes/GameHUD
    if let Some(parent) = theme_dir.parent() { // themes
        if let Some(parent2) = parent.parent() { // res or root
            if parent2.join("fonts").is_dir() { return parent2.to_path_buf(); }
            if parent2.join("res").join("fonts").is_dir() { return parent2.join("res"); }
        }
    }
    let dir = exe_dir();
    if dir.join("res").join("fonts").is_dir() { return dir.join("res"); }
    if dir.join("fonts").is_dir() { return dir; }
    PathBuf::from("res")
}

fn try_native_snapshot(rest: &[String]) -> Option<i32> {
    let wants_snapshot = rest.iter().any(|a| a == "--snapshot");
    let demo = rest.iter().any(|a| a == "--demo") || env::var("GAMEHUD_DEMO").ok().as_deref()==Some("1") || env::var("GAMEHUD_SIMU").ok().as_deref()==Some("1");
    if !wants_snapshot || !demo { return None; }
    let out = arg_value(rest, "--snapshot")?;
    let theme_dir = find_theme_dir()?;
    let res_dir = find_res_dir(&theme_dir);
    match gamehud_core::render_demo(&theme_dir, &res_dir) {
        Ok(img) => {
            if let Some(parent) = Path::new(&out).parent() { let _ = std::fs::create_dir_all(parent); }
            if let Err(e) = img.save(&out) {
                eprintln!("gamehud-app: no se pudo guardar snapshot {out}: {e}");
                return Some(1);
            }
            println!("Snapshot guardado en {out}");
            Some(0)
        }
        Err(e) => {
            eprintln!("gamehud-app: render nativo falló ({e}), usando fallback Python");
            None
        }
    }
}



#[cfg(windows)]
fn is_admin() -> bool {
    #[link(name = "shell32")]
    unsafe extern "system" { fn IsUserAnAdmin() -> i32; }
    unsafe { IsUserAnAdmin() != 0 }
}
#[cfg(not(windows))]
fn is_admin() -> bool { false }

#[cfg(windows)]
fn relaunch_self_elevated(args: &[String]) -> i32 {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    fn wide(s: &str) -> Vec<u16> { OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect() }
    fn quote(a: &str) -> String {
        if a.is_empty() || a.chars().any(|c| c==' ' || c=='\t' || c=='"') {
            format!("\"{}\"", a.replace('"', "\\\""))
        } else { a.to_string() }
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(hwnd: isize, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    }
    let exe = match env::current_exe() { Ok(p) => p.to_string_lossy().to_string(), Err(e) => { eprintln!("gamehud-app: no se pudo resolver exe: {e}"); return 1; } };
    let params = args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ");
    let dir = env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_string_lossy().to_string())).unwrap_or_default();
    let op = wide("runas");
    let file = wide(&exe);
    let params_w = wide(&params);
    let dir_w = wide(&dir);
    let code = unsafe { ShellExecuteW(0, op.as_ptr(), file.as_ptr(), params_w.as_ptr(), dir_w.as_ptr(), 1) };
    if (code as isize) > 32 { 0 } else { eprintln!("gamehud-app: se requiere elevación de administrador (UAC cancelado, código {code})."); 740 }
}

fn main() {
    let mut args: Vec<String> = env::args().collect();
    let _program = args.get(0).cloned().unwrap_or_else(|| "gamehud-app".to_string());
    let rest: Vec<String> = args.drain(1..).collect();

    if rest.iter().any(|a| a == "-h" || a == "--help") { print_help(); exit(0); }

    let demo_mode = rest.iter().any(|a| a == "--demo" || a == "--snapshot" || a == "--dump-sensors");
    let args_for_elev = rest.clone();

    // Native slice: --dump-sensors is demo-only in Python (GAMEHUD_DEMO/SIMU forced).
    if rest.iter().any(|a| a == "--dump-sensors") {
        let out = DumpSensors {
            demo: true,
            power: vec![
                PowerRow { label: "+12V".into(), value: Some(12.048), unit: "V".into(), status: "OK".into() },
                PowerRow { label: "+5V".into(), value: Some(5.027), unit: "V".into(), status: "OK".into() },
                PowerRow { label: "VSoC".into(), value: Some(1.187), unit: "V".into(), status: "OK".into() },
                PowerRow { label: "CPU PWR".into(), value: Some(87.4), unit: "W".into(), status: "OK".into() },
                PowerRow { label: "GPU PWR".into(), value: Some(143.6), unit: "W".into(), status: "OK".into() },
            ],
        };
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
        exit(0);
    }

    // Native slice: demo snapshot (no admin / no hardware)
    if let Some(code) = try_native_snapshot(&rest) {
        exit(code);
    }

    // Demo/snapshot modes must not require admin/UAC. Prefer Python source path over elevated legacy exe.
    let prefer_python = demo_mode || rest.iter().any(|a| a == "--theme-screenshots");

    // Native monitor mode: if delegating to legacy exe and not admin, self-elevate (UAC) then exit.
    #[cfg(windows)]
    if !prefer_python && !is_admin() {
        if let Some(_legacy_exe) = find_legacy_exe() {
            let code = relaunch_self_elevated(&args_for_elev);
            exit(code);
        }
    }

    let (program, mut prefix) = find_legacy(prefer_python);
    prefix.extend(rest.iter().cloned());
    let mut cmd = Command::new(&program);
    cmd.args(&prefix);
    cmd.env("GAMEHUD_RUST_FRONTDOOR", "1");
    // Run from executable directory so legacy main finds its assets/config.
    if let Some(dir) = env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        cmd.current_dir(dir);
    }
    // CLI demo modes: force simulated env like Python does.
    if prefer_python {
        cmd.env("GAMEHUD_SIMU", "1");
        cmd.env("GAMEHUD_DEMO", "1");
    }
    let status = match cmd.status() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("gamehud-app frontdoor: no se pudo lanzar {program}: {e}");
            exit(127);
        }
    };
    exit(status.code().unwrap_or(1));
}

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    // No embedded admin manifest: front door decides when to self-elevate.
    // This allows native --demo/--snapshot/--dump-sensors to run without UAC.
    println!("cargo:rerun-if-changed=build.rs");
    let _ = (env::var("OUT_DIR"), fs::write(PathBuf::from(""), ""), PathBuf::new());
}

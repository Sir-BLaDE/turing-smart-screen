use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() != "windows" {
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest = out.join("gamehud-app.manifest");
    fs::write(&manifest, r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.0.0.0" processorArchitecture="*" name="GameHUD.RustFrontDoor" type="win32"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="requireAdministrator" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>
"#).unwrap();

    let rc = out.join("manifest.rc");
    // For mingw-w64 windres, manifest resource type is RT_MANIFEST (24), id 1.
    fs::write(&rc, format!("1 24 \"{}\"\n", manifest.display().to_string().replace('\\', "/"))).unwrap();

    let obj = out.join("manifest.o");
    // try windres names
    let windres = ["windres", "x86_64-w64-mingw32-windres"]
        .iter()
        .find(|n| Command::new(n).arg("--version").output().is_ok())
        .copied()
        .unwrap_or("windres");
    let status = Command::new(windres)
        .args(["-i", rc.to_str().unwrap(), "-o", obj.to_str().unwrap()])
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg={}", obj.display());
        }
        Ok(s) => {
            println!("cargo:warning=windres failed with {s}; building without embedded manifest");
        }
        Err(e) => {
            println!("cargo:warning=windres not runnable ({e}); building without embedded manifest");
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
}

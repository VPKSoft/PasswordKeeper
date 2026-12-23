use std::{env, fs, path::Path, process::Command};

const HOST_PROGRAM: &str = "password-keeper-browser-host";

fn main() {
    build_browser_host();
    tauri_build::build()
}

/// Builds the small program that the browsers start. It is inside the app, which writes it to a place that stays the
/// same: an AppImage runs from a temporary folder, and on Windows a program in use couldn't be updated.
fn build_browser_host() {
    let out = env::var("OUT_DIR").unwrap();
    let target = env::var("TARGET").unwrap();
    // A folder of its own, as Cargo is already using the ordinary one
    let target_dir = Path::new(&out).join("browser-host");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=crates/browser-host/src");
    println!("cargo:rerun-if-changed=crates/browser-host/Cargo.toml");
    let status = Command::new(env::var("CARGO").unwrap())
        .args(["build", "--release", "--locked", "--target", &target])
        .args(["--manifest-path", "crates/browser-host/Cargo.toml"])
        .arg("--target-dir")
        .arg(&target_dir)
        // Clippy would only check the program
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .env_remove("RUSTC_WRAPPER")
        .status()
        .expect("Cargo could not be started.");
    assert!(status.success(), "Building the browser host failed.");
    let suffix = env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let name = format!("{HOST_PROGRAM}{}", if suffix { ".exe" } else { "" });
    let program = target_dir.join(target).join("release").join(name);
    fs::copy(program, Path::new(&out).join("browser-host-program")).unwrap();
}

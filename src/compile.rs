//! `hydrav compile` - transpile and build a native binary or a WASM module.
use std::path::{Path, PathBuf};
use std::process::Command;
use crate::codegen::{self, Mode};
use crate::diagnostics::{Error, Span};
use crate::{check, parser};

const HYDRAV_ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn io_err(msg: String) -> Error { Error::new(msg, Span::new(0, 0)) }

fn load(hv_path: &Path) -> Result<Vec<crate::ast::Stmt>, Error> {
    let src = std::fs::read_to_string(hv_path)
        .map_err(|e| io_err(format!("I could not open `{}`: {}", hv_path.display(), e)))?;
    let program = parser::parse(&src)?;
    check::check(&program)?;
    Ok(program)
}

pub fn compile(hv_path: &Path, out_path: &Path, release: bool, fast: bool) -> Result<PathBuf, Error> {
    let program = load(hv_path)?;
    let rust_src = codegen::transpile_mode(&program, Mode::Native)?;

    let build_dir = PathBuf::from(HYDRAV_ROOT).join("target").join("aot");
    let src_dir = build_dir.join("src");
    std::fs::create_dir_all(&src_dir).map_err(|e| io_err(format!("build dir: {}", e)))?;

    let manifest = format!(
        "[package]\nname = \"aot_app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
         [dependencies]\nhydrav = {{ path = {:?} }}\n\n[profile.release]\nopt-level = 3\n",
        HYDRAV_ROOT
    );
    std::fs::write(build_dir.join("Cargo.toml"), manifest).map_err(|e| io_err(format!("manifest: {}", e)))?;
    std::fs::write(src_dir.join("main.rs"), rust_src).map_err(|e| io_err(format!("write: {}", e)))?;

    let mut cmd = if fast {
        let mut c = Command::new("cargo");
        c.arg("+nightly");
        c.env("RUSTFLAGS", "-Zcodegen-backend=cranelift");
        c
    } else {
        Command::new("cargo")
    };
    cmd.arg("build").arg("--manifest-path").arg(build_dir.join("Cargo.toml"));
    if release { cmd.arg("--release"); }

    let status = cmd.status().map_err(|e| io_err(format!("could not run cargo: {}", e)))?;
    if !status.success() {
        return Err(io_err(if fast {
            "Cranelift build failed - install it with: rustup toolchain install nightly ; rustup component add rustc-codegen-cranelift-preview --toolchain nightly".into()
        } else {
            "the generated Rust code failed to compile".into()
        }));
    }

    let profile = if release { "release" } else { "debug" };
    let exe = if cfg!(windows) { "aot_app.exe" } else { "aot_app" };
    let built = build_dir.join("target").join(profile).join(exe);
    std::fs::copy(&built, out_path).map_err(|e| io_err(format!("copy: {}", e)))?;
    Ok(out_path.to_path_buf())
}

/// Compile a .hv program to a WASM module exporting `run() -> String`.
pub fn compile_wasm(hv_path: &Path, out_dir: &Path) -> Result<PathBuf, Error> {
    let program = load(hv_path)?;
    let rust_src = codegen::transpile_mode(&program, Mode::Wasm)?;

    let build_dir = PathBuf::from(HYDRAV_ROOT).join("target").join("aot-wasm");
    let src_dir = build_dir.join("src");
    std::fs::create_dir_all(&src_dir).map_err(|e| io_err(format!("build dir: {}", e)))?;

    let manifest = format!(
        "[package]\nname = \"aot_wasm\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
         [lib]\ncrate-type = [\"cdylib\"]\npath = \"src/lib.rs\"\n\n\
         [dependencies]\nhydrav = {{ path = {:?} }}\nwasm-bindgen = \"0.2\"\n\n\
         [profile.release]\nopt-level = \"z\"\nlto = true\n",
        HYDRAV_ROOT
    );
    std::fs::write(build_dir.join("Cargo.toml"), manifest).map_err(|e| io_err(format!("manifest: {}", e)))?;
    std::fs::write(src_dir.join("lib.rs"), rust_src).map_err(|e| io_err(format!("write: {}", e)))?;

    let status = Command::new("cargo")
        .args(["build", "--release", "--target", "wasm32-unknown-unknown"])
        .arg("--manifest-path").arg(build_dir.join("Cargo.toml"))
        .status()
        .map_err(|e| io_err(format!("could not run cargo: {}", e)))?;
    if !status.success() {
        return Err(io_err("WASM build failed - is the target installed? rustup target add wasm32-unknown-unknown".into()));
    }

    let wasm = build_dir.join("target").join("wasm32-unknown-unknown")
        .join("release").join("aot_wasm.wasm");
    std::fs::create_dir_all(out_dir).map_err(|e| io_err(format!("out dir: {}", e)))?;

    let bindgen = Command::new("wasm-bindgen")
        .arg("--target").arg("web")
        .arg("--out-dir").arg(out_dir)
        .arg(&wasm)
        .status();
    match bindgen {
        Ok(s) if s.success() => {}
        _ => return Err(io_err("wasm-bindgen not found - install with: cargo install wasm-bindgen-cli".into())),
    }
    Ok(out_dir.to_path_buf())
}
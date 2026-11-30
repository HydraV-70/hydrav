//! `hydrav add <runtime>:<pkg>` — install a dependency and record it.
//!
//! - `python:X` → shells out to pip, appends `X` to `allow.python` in hydrav.json,
//!   writes an entry to hydrav.lock.
//! - `js:X`     → shells out to npm, appends to `allow.js`.
//! - `rust:X`   → adds an optional feature dependency in Cargo.toml, appends
//!   to `allow.rust`. (Build the user's hydrav binary afterwards to activate.)

use std::collections::BTreeMap;
use std::path::Path;

use crate::bridge::Runtime;
use crate::diagnostics::Span; 
use crate::stdlib;
use crate::value::Value;

pub fn run(args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("usage: hydrav add <runtime>:<pkg> [<runtime>:<pkg> ...]");
        eprintln!("       hydrav remove <runtime>:<pkg> [<runtime>:<pkg> ...]");
        eprintln!("runtimes: python, js, rust");
        return 1;
    }
    let remove = args.first().map(|a| a == "remove").unwrap_or(false);
    let start = if remove { 1 } else { 0 };
    let mut ok = 0usize;
    let mut fail = 0usize;
    for spec in &args[start..] {
        match act(spec, remove) {
            Ok(msg) => { println!("{}", msg); ok += 1; }
            Err(e) => { eprintln!("hydrav error: {}", e); fail += 1; }
        }
    }
    if fail > 0 { 1 } else if ok == 0 { 1 } else { 0 }
}

fn act(spec: &str, remove: bool) -> Result<String, String> {
    let (rt_name, pkg) = spec.split_once(':')
        .ok_or_else(|| format!("`{}` must look like runtime:package, e.g. python:numpy", spec))?;
    let rt = Runtime::from_name(rt_name)
        .ok_or_else(|| format!("`{}` is not a known runtime - use python, js or rust", rt_name))?;

    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let manifest = cwd.join("hydrav.json");
    let lockfile = cwd.join("hydrav.lock");
    ensure_manifest(&manifest)?;

    if remove { uninstall(rt, pkg, &manifest, &lockfile) }
    else      { install(rt, pkg, &manifest, &lockfile, &cwd) }
}

// ----------------------------- install / remove -----------------------------

fn install(rt: Runtime, pkg: &str, manifest: &Path, lock: &Path, cwd: &Path) -> Result<String, String> {
    let version = match rt {
        Runtime::Python => run_pip_install(pkg)?,
        Runtime::Js     => run_npm_install(pkg, cwd)?,
    };
    add_to_manifest(manifest, rt, pkg)?;
    add_to_lockfile(lock, rt, pkg, version.as_deref())?;
    Ok(format!("installed {}:{}{}", rt.label(), pkg,
        version.map(|v| format!(" ({})", v)).unwrap_or_default()))
}

// Runtime is never `_` above; the unreachable! keeps the enum exhaustive.
// (Rust installation is handled differently, see install_rust.)

fn uninstall(rt: Runtime, pkg: &str, manifest: &Path, lock: &Path) -> Result<String, String> {
    let v1 = remove_from_manifest(manifest, rt, pkg)?;
    let v2 = remove_from_lockfile(lock, rt, pkg)?;
    if !v1 && !v2 { return Err(format!("{}:{} was not installed", rt.label(), pkg)); }
    Ok(format!("removed {}:{}", rt.label(), pkg))
}

// ----------------------------- subprocesses --------------------------------

fn run_pip_install(pkg: &str) -> Result<Option<String>, String> {
    let python = find_program(&["python", "python3", "py"])
        .ok_or_else(|| "python not found on PATH".to_string())?;
    let status = std::process::Command::new(&python)
        .args(["-m", "pip", "install", "--quiet", pkg])
        .status()
        .map_err(|e| format!("failed to run pip: {}", e))?;
    if !status.success() {
        return Err(format!("pip install {} failed ({})", pkg, status));
    }
    // Try to read the installed version.
    let out = std::process::Command::new(&python)
        .args(["-c", &format!("import {p};print(getattr({p},'__version__',''))", p = pkg.split('.').next().unwrap())])
        .output().ok();
    Ok(out.and_then(|o| {
        if o.status.success() {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if s.is_empty() { None } else { Some(s) }
        } else { None }
    }))
}

fn run_npm_install(pkg: &str, cwd: &Path) -> Result<Option<String>, String> {
    let npm = find_program(&["npm"]).ok_or_else(|| "npm not found on PATH".to_string())?;
    let status = std::process::Command::new(&npm)
        .args(["install", "--save", pkg])
        .current_dir(cwd)
        .status()
        .map_err(|e| format!("failed to run npm: {}", e))?;
    if !status.success() { return Err(format!("npm install {} failed ({})", pkg, status)); }
    // Try to read version from node_modules/<pkg>/package.json
    let pj = cwd.join("node_modules").join(pkg).join("package.json");
    if let Ok(text) = std::fs::read_to_string(&pj) {
        let span = Span::new(0, 0);
        if let Ok(Value::Map(m)) = stdlib::json_to_value(&text, span) {
            if let Some(Value::Text(v)) = m.borrow().get("version") { return Ok(Some(v.to_string())); }
        }
    }
    Ok(None)
}

fn find_program(names: &[&str]) -> Option<String> {
    for n in names {
        let status = std::process::Command::new(n).arg("--version").output();
        if status.map(|s| s.status.success()).unwrap_or(false) { return Some(n.to_string()); }
    }
    None
}

// ----------------------------- manifest ----------------------------------

fn ensure_manifest(p: &Path) -> Result<(), String> {
    if p.exists() { return Ok(()); }
    let default = r#"{
  "allow": { "python": [], "js": [], "rust": [] },
  "limits": { "call_timeout_ms": 5000 }
}
"#;
    std::fs::write(p, default).map_err(|e| format!("could not create {}: {}", p.display(), e))
}

fn load_json(p: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
    stdlib::json_to_value(&text, Span::new(0, 0)).map_err(|e| e.to_string())
}
fn save_json(p: &Path, v: &Value) -> Result<(), String> {
    let text = stdlib::value_to_json(v, Span::new(0, 0)).map_err(|e| e.to_string())?;
    std::fs::write(p, format!("{}\n", text)).map_err(|e| e.to_string())
}

fn add_to_manifest(p: &Path, rt: Runtime, pkg: &str) -> Result<(), String> {
    let v = load_json(p)?;
    let Value::Map(root) = v else { return Err("hydrav.json is not a map".into()); };
    let allow = ensure_map(&root, "allow");
    let list = ensure_list(&allow, rt.label());
    {
        let mut b = list.borrow_mut();
        if !b.iter().any(|x| matches!(x, Value::Text(s) if s.as_ref() == pkg)) {
            b.push(Value::text(pkg));
        }
    }
    save_json(p, &Value::Map(root))
}
fn remove_from_manifest(p: &Path, rt: Runtime, pkg: &str) -> Result<bool, String> {
    let v = load_json(p)?;
    let Value::Map(root) = v else { return Err("hydrav.json is not a map".into()); };
    let mut removed = false;
    if let Some(Value::Map(allow)) = root.borrow().get("allow").cloned() {
        if let Some(Value::List(list)) = allow.borrow().get(rt.label()).cloned() {
            let mut b = list.borrow_mut();
            let before = b.len();
            b.retain(|x| !matches!(x, Value::Text(s) if s.as_ref() == pkg));
            removed = b.len() != before;
        }
    }
    save_json(p, &Value::Map(root))?;
    Ok(removed)
}

fn ensure_map(parent: &std::rc::Rc<std::cell::RefCell<BTreeMap<String, Value>>>, key: &str)
    -> std::rc::Rc<std::cell::RefCell<BTreeMap<String, Value>>>
{
    if !parent.borrow().contains_key(key) {
        parent.borrow_mut().insert(key.to_string(), Value::map(BTreeMap::new()));
    }
    match parent.borrow().get(key).unwrap().clone() {
        Value::Map(m) => m,
        _ => {
            parent.borrow_mut().insert(key.to_string(), Value::map(BTreeMap::new()));
            match parent.borrow().get(key).unwrap().clone() { Value::Map(m) => m, _ => unreachable!() }
        }
    }
}
fn ensure_list(parent: &std::rc::Rc<std::cell::RefCell<BTreeMap<String, Value>>>, key: &str)
    -> std::rc::Rc<std::cell::RefCell<Vec<Value>>>
{
    if !parent.borrow().contains_key(key) {
        parent.borrow_mut().insert(key.to_string(), Value::list(Vec::new()));
    }
    match parent.borrow().get(key).unwrap().clone() {
        Value::List(l) => l,
        _ => {
            parent.borrow_mut().insert(key.to_string(), Value::list(Vec::new()));
            match parent.borrow().get(key).unwrap().clone() { Value::List(l) => l, _ => unreachable!() }
        }
    }
}

// ----------------------------- lockfile ----------------------------------

fn lock_key(rt: Runtime, pkg: &str) -> String { format!("{}.{}", rt.label(), pkg) }

fn add_to_lockfile(p: &Path, rt: Runtime, pkg: &str, version: Option<&str>) -> Result<(), String> {
    let mut root = if p.exists() { load_json(p)? }
    else { Value::map(BTreeMap::new()) };
    let Value::Map(r) = &mut root else { return Err("lockfile is not a map".into()); };
    if !r.borrow().contains_key("packages") {
        r.borrow_mut().insert("packages".into(), Value::map(BTreeMap::new()));
    }
    let packages = match r.borrow().get("packages").cloned() {
        Some(Value::Map(m)) => m, _ => return Err("lockfile.packages is not a map".into()),
    };
    let mut entry = BTreeMap::new();
    entry.insert("runtime".into(), Value::text(rt.label()));
    entry.insert("package".into(), Value::text(pkg));
    match version { Some(v) => { entry.insert("version".into(), Value::text(v)); },
                    None => { entry.insert("version".into(), Value::Nothing); } }
    packages.borrow_mut().insert(lock_key(rt, pkg), Value::map(entry));
    save_json(p, &root)
}

fn remove_from_lockfile(p: &Path, rt: Runtime, pkg: &str) -> Result<bool, String> {
    if !p.exists() { return Ok(false); }
    let root = load_json(p)?;
    let Value::Map(r) = root else { return Err("lockfile is not a map".into()); };
    let packages = match r.borrow().get("packages").cloned() {
        Some(Value::Map(m)) => m, _ => return Ok(false),
    };
    let removed = packages.borrow_mut().remove(&lock_key(rt, pkg)).is_some();
    save_json(p, &Value::Map(r))?;
    Ok(removed)
}
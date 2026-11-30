//! hydrav command line tool.
use std::path::{Path, PathBuf};
use std::time::Duration;

use hydrav::{bridge, check, diagnostics, interp::Interp, load_manifest, parser, repl};

const HELP: &str = "\
Hydrav - programming in simple English
  
  hydrav compile <file.hv> [--out name] [--target wasm] [--fast] [--debug]
  hydrav compile <file.hv> [--out name] [--debug]  compile to a native binary
  hydrav fmt <file.hv> [--style english|symbolic|mixed]  format a file
  hydrav add <runtime>:<pkg> [<runtime>:<pkg> ...]       install + record
  hydrav remove <runtime>:<pkg>                          uninstall + unrecord
  hydrav run <file.hv> [flags]     run a program
  hydrav <file.hv>                 same as run
  hydrav check <file.hv>           find mistakes without running
  hydrav ast <file.hv>             show the parsed program
  hydrav repl                      interactive shell
  hydrav new <name>                create a starter project
  hydrav version                   show the version

flags:
  --allow python:numpy             grant one package (repeatable)
  --workers <dir>                  folder holding py_worker.py / js_worker.js
  --timeout <ms>                   bridge call timeout
  --max-steps N                    stop a runaway program
  --args a b c                     values for call sys.args()
";

fn main() { std::process::exit(real_main()); }

fn real_main() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() { print!("{}", HELP); return 0; }
    let cmd = args[0].as_str();
    let rest = &args[1..];
    match cmd {
                "fmt" => {
            let mut file: Option<String> = None;
            let mut style = hydrav::formatter::Style::English;
            let mut write_back = false;
            let mut i = 0;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--style" if i + 1 < rest.len() => {
                        style = hydrav::formatter::Style::parse(&rest[i + 1]).unwrap_or_else(|| {
                            eprintln!("style must be english, symbolic or mixed");
                            std::process::exit(1);
                        });
                        i += 1;
                    }
                    "--write" | "-w" => write_back = true,
                    other => if file.is_none() { file = Some(other.to_string()); },
                }
                i += 1;
            }
            let file = match file { Some(f) => f, None => { eprintln!("which .hv file?"); return 1; } };
            let src = match std::fs::read_to_string(&file) {
                Ok(s) => s, Err(e) => { eprintln!("hydrav error: {}", e); return 1; }
            };
            match hydrav::formatter::format(&src, style) {
                Ok(out) => {
                    if write_back {
                        if let Err(e) = std::fs::write(&file, &out) {
                            eprintln!("hydrav error: {}", e); return 1;
                        }
                        println!("formatted {}", file);
                    } else {
                        print!("{}", out);
                    }
                    0
                }
                Err(e) => { eprint!("{}", hydrav::diagnostics::render(&e, &file, &src)); 1 }
            }
        }
        "add" | "remove" => hydrav::add::run(&args),
        "help" | "--help" | "-h" => { print!("{}", HELP); 0 }
        "version" | "--version" | "-V" => { println!("hydrav {}", env!("CARGO_PKG_VERSION")); 0 }
        "repl" => repl::run(),
        "new" => new_project(rest.first().map(|s| s.as_str()).unwrap_or("my_project")),
        "run" => run_cmd(rest, false, false),
        "check" => run_cmd(rest, true, false),
        "ast" => run_cmd(rest, false, true),

        // ↓↓↓ the new arm goes here ↓↓↓
        "highlight" | "hl" => {
            let file = match rest.first() { Some(f) => f, None => { eprintln!("which .hv file?"); return 1; } };
            match std::fs::read_to_string(file) {
                Ok(src) => {
                    hydrav::highlight::enable_ansi();
                    print!("{}", hydrav::highlight::highlight(&src));
                    0
                }
                Err(e) => { eprintln!("hydrav error: {}", e); 1 }
            }
        }
        // ↑↑↑ end of new arm ↑↑↑
        "compile" => {
            let mut file: Option<String> = None;
            let mut out: Option<String> = None;
            let mut release = true;
            let mut target_wasm = false;
            let mut fast = false;
            let mut i = 0;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--out" | "-o" => { if i + 1 < rest.len() { out = Some(rest[i + 1].clone()); i += 1; } }
                    "--debug" => release = false,
                    "--fast" => fast = true,
                    "--target" => { if i + 1 < rest.len() { target_wasm = rest[i + 1] == "wasm"; i += 1; } }
                    other => if file.is_none() { file = Some(other.to_string()); },
                }
                i += 1;
            }
            let file = match file { Some(f) => f, None => { eprintln!("which .hv file?"); return 1; } };
            let hv = std::path::PathBuf::from(&file);
            let stem = hv.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "app".into());

            let result = if target_wasm {
                let dir = std::path::PathBuf::from(out.clone().unwrap_or_else(|| format!("{}_wasm", stem)));
                hydrav::compile::compile_wasm(&hv, &dir)
            } else {
                let default_out = if cfg!(windows) { format!("{}.exe", stem) } else { stem.clone() };
                let out_path = std::path::PathBuf::from(out.clone().unwrap_or(default_out));
                hydrav::compile::compile(&hv, &out_path, release, fast)
            };

            match result {
                Ok(p) => { println!("compiled -> {}", p.display()); 0 }
                Err(e) => {
                    let src = std::fs::read_to_string(&file).unwrap_or_default();
                    eprint!("{}", hydrav::diagnostics::render(&e, &file, &src));
                    1
                }
            }
        }
        other if other.ends_with(".hv") => run_cmd(&args, false, false),
        other => { eprintln!("I do not know the command `{}`\n\n{}", other, HELP); 1 }
    }
}

#[derive(Default)]
struct Opts {
    file: Option<String>,
    script_args: Vec<String>,
    allow: Vec<String>,
    workers: Option<String>,
    timeout: u64,
    max_steps: u64,
}

fn parse_opts(args: &[String]) -> Opts {
    let mut o = Opts::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--args" => { o.script_args = args[i + 1..].to_vec(); break; }
            "--allow" => { if i + 1 < args.len() { o.allow.push(args[i + 1].clone()); i += 1; } }
            "--workers" => { if i + 1 < args.len() { o.workers = Some(args[i + 1].clone()); i += 1; } }
            "--timeout" => { if i + 1 < args.len() { o.timeout = args[i + 1].parse().unwrap_or(0); i += 1; } }
            "--max-steps" => { if i + 1 < args.len() { o.max_steps = args[i + 1].parse().unwrap_or(0); i += 1; } }
            other => if o.file.is_none() { o.file = Some(other.to_string()); },
        }
        i += 1;
    }
    o
}

fn run_cmd(args: &[String], check_only: bool, show_ast: bool) -> i32 {
    let o = parse_opts(args);
    let file = match &o.file { Some(f) => f.clone(), None => { eprintln!("which .hv file should I run?"); return 1; } };
    let path = PathBuf::from(&file);
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => { eprintln!("hydrav error: I could not open `{}`: {}", file, e); return 1; }
    };
    let result = (|| -> Result<(), diagnostics::Error> {
        let prog = parser::parse(&src)?;
        check::check(&prog)?;
        if show_ast { println!("{:#?}", prog); return Ok(()); }
        if check_only { return Ok(()); }

        let mut it = Interp::new();
        it.script_args = o.script_args.clone();
        it.max_steps = o.max_steps;
        let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
        it.base_dir = dir.clone();
        if let Some(w) = &o.workers { it.bridges = bridge::Pool::new(PathBuf::from(w)); }
        load_manifest(&mut it.bridges, &dir);
        if let Ok(cwd) = std::env::current_dir() { load_manifest(&mut it.bridges, &cwd); }
        if o.timeout > 0 { it.bridges.timeout = Duration::from_millis(o.timeout); }
        for a in &o.allow {
            match a.split_once(':') {
                Some((rt, pkg)) => match bridge::Runtime::from_name(rt) {
                    Some(r) => it.bridges.permit(r, pkg),
                    None => return Err(diagnostics::Error::new(
                        format!("`{}` is not a bridge - use python or js", rt), diagnostics::Span::new(0, 0))),
                },
                None => return Err(diagnostics::Error::new(
                    format!("--allow needs runtime:package, got `{}`", a), diagnostics::Span::new(0, 0))
                    .with_hint("example: --allow python:numpy")),
            }
        }
        it.run(&prog)
    })();
    match result {
        Ok(()) => { if check_only { println!("{} is good - no mistakes found", file); } 0 }
        Err(e) => { eprint!("{}", diagnostics::render(&e, &file, &src)); 1 }
    }
}

fn new_project(name: &str) -> i32 {
    let dir = Path::new(name);
    if let Err(e) = std::fs::create_dir_all(dir) { eprintln!("hydrav error: {}", e); return 1; }
    let main = dir.join("main.hv");
    let body = "// my first Hydrav program\nuse math\n\nlet(name) ask text(What is your name? )\nshow text(Hello ) joined with let(name)\nshow call math.sqrt(numb(144))\n";
    let manifest = "{\n  \"allow\": { \"python\": [], \"js\": [], \"rust\": [] },\n  \"limits\": { \"call_timeout_ms\": 5000 }\n}\n";
    if let Err(e) = std::fs::write(&main, body) { eprintln!("hydrav error: {}", e); return 1; }
    if let Err(e) = std::fs::write(dir.join("hydrav.json"), manifest) { eprintln!("hydrav error: {}", e); return 1; }
    println!("created {}", main.display());
    println!("run it with: hydrav run {}", main.display());
    0
}
# Changelog

All notable changes to Hydrav. Format follows Keep a Changelog;
versioning follows SemVer with the stability rule in SPEC.md §10.

## [0.3.0] - 2026-11-30

### Added
- **AOT compilation**: `hydrav compile app.hv` → native binary via a Rust transpiler
- **WebAssembly**: `hydrav compile app.hv --target wasm`, plus a browser playground
  (`playground/`) exposing run / check / format
- **Cranelift fast path**: `hydrav compile --fast` uses rustc's Cranelift backend
- **Debugger (DAP)**: `hydrav-dap` — breakpoints, step over/in/out, variables, call stack
- **Language server**: `hydrav-lsp` — diagnostics, hover, completion, go-to-definition, formatting
- **Concurrency**: `task` module — `channel`, `spawn`, `send`, `recv`, `try_recv`, `close`,
  `join`, `len`, `is_closed`. Workers share no mutable state; values cross as snapshots.
- **Symbolic aliases**: `+ * % == != > < >= <= && ||` alongside the English words
- **Formatter**: `hydrav fmt [--style english|symbolic] [--write]`
- **Package manager**: `hydrav add python:numpy` / `hydrav remove`, writes `hydrav.lock`
- **Terminal colour**: `hydrav highlight app.hv`
- `sys.modules` lists available libraries

### Changed
- Core is **zero-dependency** again; LSP and DAP are optional (`--features lsp,debug`)
- `hydrav-lsp` and `hydrav-dap` now require `--features full` (or their own feature)

### Fixed
- `fmt --style symbolic` no longer emits operators the lexer cannot read back
- Time and thread usage is guarded for `wasm32` targets

### Known limitations
- `task.spawn` is interpreter-only (not available in AOT binaries or WASM)
- `hydrav add rust:<crate>` is not wired; edit `Cargo.toml` manually
- Error columns are offset when the source uses symbolic operators
- Worker stdout may interleave; channel ordering between workers is not deterministic

## [Unreleased]
### Added
- `hydrav highlight` — ANSI colouring in any terminal
- VS Code extension: grammar, snippets, folding, `.hv` file icon
- logo, Windows `.ico`, file association script

## [0.2.0] - 2026-11-29
### Added
- Python bridge: `use python(numpy) as np`, deep paths like `np.linalg.solve`
- Node bridge: `use js(lodash) as _`, sync and async results
- native Rust modules behind cargo features: `regex`, `serial`
- `hydrav.json` capability manifest with per-package permissions
- bridge call timeouts with worker kill-and-restart
- CLI flags `--allow`, `--workers`, `--timeout`, `--max-steps`
- `sys.modules()` listing builtin and compiled-in native modules
- public `stdlib::json_to_value` / `stdlib::value_to_json`

### Changed
- `use` accepts `python(...)`, `js(...)`, `node(...)`, `rust(...)`, `script(...)`
- call paths longer than two segments allowed for bridge libraries

### Fixed
- `stdlib::arg` returns a reference, removing eight type errors
- `jdump` no longer borrows a dropped temporary when writing numbers

## [0.1.0] - 2026-11-28
### Added
- lexer with multi-word English operators
- Pratt-precedence parser, static checker, tree-walking interpreter
- `numb` `text` `tru(y)` `fal(n)` `nul()`, `let(x)`, `set ... to`
- `if so` / `if not so` / `if not`, `repeat`, `repeat with`, `conloop`, `stop`, `skip`
- `make ... with ... end make`, `give back`, recursion, closures
- `list(...)`, `map(k to v)`, `at` indexing
- `try` / `catch` / `fail`
- ten standard libraries: math text list map convert time file random sys json
- `use script(other.hv)` user modules
- REPL, `run` / `check` / `ast` / `new`, plain-English diagnostics
- 12 integration test groups

[Unreleased]: https://github.com/YOU/hydrav/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/YOU/hydrav/releases/tag/v0.2.0
[0.1.0]: https://github.com/YOU/hydrav/releases/tag/v0.1.0
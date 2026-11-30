# Tooling

## Compile to a native binary
```sh
hydrav compile app.hv                 # -> app.exe / app
hydrav compile app.hv --out tool.exe
hydrav compile app.hv --debug         # unoptimised, faster build
hydrav compile app.hv --fast          # Cranelift backend (needs nightly)
```
The transpiler emits Rust that calls the same runtime as the interpreter, so output is
identical. Bridges (`python`/`js`/`rust`) and `use script(...)` are interpreter-only.

Cranelift setup:
```sh
rustup toolchain install nightly
rustup component add rustc-codegen-cranelift-preview --toolchain nightly
```

## Compile to WebAssembly
```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli
hydrav compile app.hv --target wasm --out app_wasm
```
Produces a module exporting `run() -> String`.

## Formatter
```sh
hydrav fmt app.hv                     # print formatted
hydrav fmt app.hv --write             # rewrite in place
hydrav fmt app.hv --style symbolic    # + * % == && ...
```
`minus`, `divided by` and `joined with` stay as words in symbolic style so the output
always re-parses.

## Packages
```sh
hydrav add python:numpy js:lodash
hydrav remove python:numpy
```
Updates `hydrav.json` and writes `hydrav.lock`.

## Editor
Build the language server and debugger:
```sh
cargo build --release --features full
```
Then install the extension from `editors/vscode`. F5 debugs the open `.hv` file.

## Playground
```sh
cargo install wasm-pack
cd playground/wasm && wasm-pack build --target web --out-dir ../pkg
python -m http.server 8080   # from repo root, open /playground/
```
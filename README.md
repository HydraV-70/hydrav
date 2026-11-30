<div align="center">
  <img src="assets/logo-256.png" width="128" alt="Hydrav">
  <h1>Hydrav</h1>
  <p><b>Programming that reads like instructions.</b><br>
  English syntax · Rust engine · reach into Rust, Python and JavaScript libraries</p>
</div>

# Hydrav

**Programming in simple English** — with a Rust core, native compilation, and a debugger.

```
let(name) ask text(What is your name? )
show text(Hello ) joined with let(name)

repeat with let(i) from numb(1) to numb(5)
    if so let(i) % numb(2) == numb(0)
        show let(i)
    end if
end repeat
```

English or symbols — both work: `numb(2) plus numb(3)` and `numb(2) + numb(3)`.

## Install

Binaries on the [Releases](../../releases) page, or `cargo install hydrav`.

## Toolchain

| Command | What it does |
|---|---|
| `hydrav run app.hv` | run |
| `hydrav compile app.hv` | **native binary** (Rust transpiler → rustc) |
| `hydrav compile app.hv --target wasm` | WebAssembly module |
| `hydrav compile app.hv --fast` | faster compile via Cranelift |
| `hydrav fmt app.hv --write` | format (`--style symbolic` optional) |
| `hydrav check app.hv` | static check |
| `hydrav highlight app.hv` | print in colour |
| `hydrav add python:numpy` | install + record a dependency |
| `hydrav repl` | interactive shell |

**Editor support:** VS Code extension in `editors/vscode` — syntax, snippets, file icons,
live diagnostics, hover, completion, go-to-definition, format-on-save, and a **debugger**
(breakpoints, stepping, variables).

**Try it in the browser:** `playground/` runs the interpreter as WebAssembly.

## Language

| | |
|---|---|
| values | `numb(10)` `text(hello)` `tru(y)` `fal(n)` `nul()` |
| variables | `let(x) numb(5)` · read `let(x)` |
| math | `plus minus multiply divided by remainder of` |
| text | `joined with` |
| compare | `is equal to` `is bigger than` `is at least` … |
| decide | `if so … if not so … if not … end if` |
| loop | `repeat` · `repeat with` · `conloop` |
| function | `make f with let(a) … give back … end make` |
| collections | `list(…)` `map(k to v)` · `at` |
| errors | `try … catch let(err) … end try` · `fail` |

## Standard library

`math` `text` `list` `map` `convert` `time` `file` `random` `sys` `json` `task`

## Concurrency

```
use task

make producer with let(ch), let(n)
    repeat with let(i) from numb(1) to let(n)
        call task.send(let(ch), let(i) multiply let(i))
    end repeat
    call task.close(let(ch))
end make

let(ch) call task.channel()
let(w) call task.spawn(text(producer), list(let(ch), numb(5)))
conloop tru(y)
    let(v) call task.recv(let(ch))
    if so call convert.is_nul(let(v))
        stop
    end if
    show let(v)
end conloop
call task.join(let(w))
```

Workers share **no mutable state** — values cross channels as snapshots, so data races
are impossible by construction.

## Three ecosystems

```
use rust(regex)              show call regex.is_match(text(\d+), let(s))
use python(numpy) as np      show call np.linalg.solve(let(a), let(b))
use js(lodash) as _          show call _.chunk(let(xs), numb(2))
```

Permissions live in `hydrav.json`; nothing runs that you haven't allowed.

## Safety tiers

| Tier | Build | Guarantees |
|---|---|---|
| 0 | core, no features | zero deps, no FFI, deterministic |
| 1 | `--features regex,serial` | + audited native code |
| 2 | `--features python,node` | + bridges, capability-gated |

## Build

```sh
cargo build --release                  # core only, zero dependencies
cargo build --release --features full  # + LSP, debugger, bridges, regex
cargo test --features full
```

## Docs
[Tutorial](docs/src/tutorial.md) · [Standard library](docs/src/stdlib.md) ·
[Cookbook](docs/src/cookbook.md) · [Specification](SPEC.md)

## License
MIT
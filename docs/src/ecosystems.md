# Rust, Python and JS libraries

Hydrav reaches three ecosystems while keeping its core small.

| Path | How | Per-call cost | Use for |
|---|---|---|---|
| Hydrav core | built in | nanoseconds | logic, loops, glue |
| Rust crate | compiled in | ~50 ns | math, serial, parsing, hot paths |
| Python package | worker process | ~0.1–0.3 ms | numpy, pandas, torch, opencv |
| npm module | Node worker | ~0.1–0.3 ms | lodash, axios, express |

The Python and Node bridges use only `std::process` — they add **zero** dependencies
and **zero** bytes to the Hydrav binary.

---

## Rust crates

Add the crate behind a feature in `Cargo.toml`:

```toml
[features]
regex = ["dep:regex"]

[dependencies]
regex = { version = "1", optional = true }
```

Wrap it in `src/native.rs` (six lines per function):

```rust
items.insert("is_match".to_string(), native("regex.is_match", Arity::Exactly(2), |a, s| {
    let pat = a[0].as_text("regex.is_match", s)?;
    let txt = a[1].as_text("regex.is_match", s)?;
    let re = regex::Regex::new(&pat).map_err(|e| Error::new(format!("bad pattern: {}", e), s))?;
    Ok(Value::Bool(re.is_match(&txt)))
}));
```

Build and use:

```sh
cargo build --release --features regex
```

```
use rust(regex)
show call regex.is_match(text(^[A-Z]{3}-[0-9]{4}$), text(ETH-2026))
show call regex.replace(text(\s+), text(a   b), text( ))
```

Available in this build: `regex`, `serial` (with `--features serial`).
List them at runtime with `call sys.modules()`.

---

## Python packages

```
use python(numpy) as np
use python(pandas) as pd
use convert

let(a) list(list(numb(3), numb(1)), list(numb(1), numb(2)))
let(b) list(numb(9), numb(8))
show call convert.text(call np.linalg.solve(let(a), let(b)))

let(df) call pd.read_csv(text(data.csv))
show call pd.DataFrame.head(let(df), numb(3))
```

Requirements:

- Python 3 on your PATH (`python`, `python3` or `py`)
- the package installed: `pip install numpy pandas`
- `workers/py_worker.py` next to the binary, or in `./workers`, or set `HYDRAV_WORKERS`

**How values cross:** numb ↔ float, text ↔ str, bool ↔ bool, list ↔ list, map ↔ dict,
`nul()` ↔ None. Returning numpy arrays gives lists; pandas objects give dicts.
Functions cannot cross the boundary.

**Keyword arguments:** pass a final map containing the key `__kwargs__`:

```
call pd.read_csv(text(data.csv), map(text(__kwargs__) to map(text(sep) to text(;))))
```

---

## JavaScript modules

```
use js(lodash) as _
show call _.chunk(list(numb(1), numb(2), numb(3), numb(4)), numb(2))
show call _.sum(list(numb(1), numb(2), numb(3)))
```

Requirements: Node on PATH, the module installed where Node resolves it
(`npm i lodash` in your project folder), and `workers/js_worker.js` present.

Async functions returning a Promise are awaited automatically.
Browser-only libraries that need `window` or the DOM will not work.

---

## Permissions: hydrav.json

Nothing runs unless it is allowed. Place `hydrav.json` next to your `.hv` file
or in the working directory:

```json
{
  "allow": {
    "python": ["numpy", "pandas"],
    "js": ["lodash"],
    "rust": ["regex", "serial"]
  },
  "limits": { "call_timeout_ms": 8000 }
}
```

Or grant one package for a single run:

```sh
hydrav run app.hv --allow python:numpy
```

A script cannot grant itself permissions. A worker that exceeds the timeout is
killed and restarted on the next call.

---

## Performance rules

1. **Never call a bridge inside a hot loop.** One call with a whole matrix, not a
   thousand calls with scalars.
2. Put numeric hot paths in a Rust module (`use rust(...)`), not in Python.
3. Keep control loops in the Hydrav core — it is deterministic and has no IPC.
4. Batch: `call np.dot(let(a), let(b))` crosses once; a Hydrav loop calling
   `np.multiply` per element crosses N times.

---

## Safety tiers

| Tier | Build | Properties |
|---|---|---|
| **0 — certified** | `cargo build --release` (no features), no manifest | no FFI, no subprocess, deterministic, statically checked, step-limited |
| **1 — engineered** | `--features regex,serial` | Tier 0 plus audited native code |
| **2 — productive** | `--features python,node` + manifest | full ecosystems, capability-gated, timeout-killed |

Bridges execute arbitrary Python or JavaScript. Tier 2 is **not** certifiable —
keep flight, control and safety logic at Tier 0 or 1 by construction.

---

## Troubleshooting

| Error | Fix |
|---|---|
| `I could not start python` | install Python 3, ensure it is on PATH |
| `I cannot find the python worker` | put `workers/` beside the binary or set `HYDRAV_WORKERS` |
| `this script is not allowed to use python package X` | add X to `hydrav.json` or `--allow python:X` |
| `ModuleNotFoundError` | `pip install X` in the same Python Hydrav launches |
| `Cannot find module 'X'` | `npm i X` in the folder you run Hydrav from |
| `X took longer than 5000 ms` | raise `limits.call_timeout_ms`, or send fewer/bigger calls |
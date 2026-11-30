# Standard library

Import with `use <module>`, call with `call <module>.<function>(…)`.
Arity is checked before your program runs.

Ten modules: `math` `text` `list` `map` `convert` `time` `file` `random` `sys` `json`.

---

## math

| Function | Args | Returns |
|---|---|---|
| `sqrt` `abs` `floor` `ceil` `round` `trunc` `sign` | 1 numb | numb |
| `sin` `cos` `tan` `asin` `acos` `atan` `exp` `ln` `log10` `degrees` `radians` | 1 numb | numb |
| `pow` `atan2` `log` `hypot` | 2 numbs | numb (`log(value, base)`) |
| `clamp` | value, low, high | numb |
| `min` `max` | 1 or more numbs | numb |

Constants: `math.pi`, `math.e`, `math.tau` — read them as values, not calls.

```
use math
show call math.sqrt(numb(144))            // 12
show call math.pow(numb(2), numb(10))     // 1024
show call math.clamp(numb(150), numb(0), numb(100))
show let(math.pi)
```

Trigonometry uses radians.

---

## text

| Function | Args | Returns |
|---|---|---|
| `length` | text | numb (characters, not bytes) |
| `upper` `lower` `trim` `reverse` | text | text |
| `split` | text, separator | list of text (empty separator → characters) |
| `join` | list of text, separator | text |
| `replace` | text, from, to | text (all occurrences) |
| `contains` `starts` `ends` | text, needle | bool |
| `slice` | text, start [, end] | text (character indices, clamped) |
| `find` | text, needle | numb index, or `numb(-1)` |
| `repeat` | text, count | text |
| `chars` `lines` | text | list of text |
| `pad_left` `pad_right` | text, width, pad | text |

```
use text
show call text.upper(text(hydrav))
show call text.split(text(a,b,c), text(,))
show call text.join(list(text(a), text(b)), text(-))
show call text.slice(text(hydrav), numb(0), numb(5))   // hydra
show call text.find(text(hydrav), text(dra))           // 2
```

`join` requires every item to be text — convert numbers first.

---

## list

| Function | Args | Returns | Mutates? |
|---|---|---|---|
| `length` `is_empty` | list | numb / bool | no |
| `push` | list, value | the list | **yes** |
| `pop` | list | removed value | **yes** |
| `insert` | list, index, value | the list | **yes** |
| `remove` | list, index | removed value | **yes** |
| `set` | list, index, value | the list | **yes** |
| `get` | list, index | value or `nul()` | no |
| `slice` | list, start [, end] | new list | no |
| `contains` `count` `find` | list, value | bool / numb / numb (-1) | no |
| `reverse` `sort` `unique` | list | new list | no |
| `concat` | list, list | new list | no |
| `range` | [start,] end [, step] | new list | no |
| `sum` `min` `max` | list of numbs | numb | no |
| `first` `last` | list | value or `nul()` | no |

```
use list
let(xs) list(numb(3), numb(1), numb(2))
call list.push(let(xs), numb(9))      // xs is now [3,1,2,9]
show call list.sort(let(xs))          // [1,2,3,9] — xs unchanged
show call list.range(numb(1), numb(5))// [1,2,3,4]
show call list.sum(let(xs))
```

`sort` needs a list of only numbs or only texts. Indices start at `numb(0)`.

---

## map

| Function | Args | Returns | Mutates? |
|---|---|---|---|
| `length` | map | numb | no |
| `keys` `values` | map | list | no |
| `has` | map, key | bool | no |
| `get` | map, key [, default] | value / default / `nul()` | no |
| `set` | map, key, value | the map | **yes** |
| `remove` | map, key | removed value or `nul()` | **yes** |
| `merge` | map, map | new map (right wins) | no |
| `pairs` | map | list of `[key, value]` lists | no |

```
use map
let(m) map(text(a) to numb(1))
call map.set(let(m), text(b), numb(2))
show call map.get(let(m), text(z), numb(0))   // 0, no error
show call map.keys(let(m))
```

Keys are always text and iterate in sorted order.

---

## convert

| Function | Args | Returns |
|---|---|---|
| `text` | any value | text (what `show` would print) |
| `numb` | text / numb / bool | numb (text must look like `12` or `3.5`) |
| `bool` | bool / numb / text | bool (`y yes true` / `n no false`; numb ≠ 0) |
| `int` | numb | numb, truncated toward zero |
| `list` | text / map / list | list (characters, or `[key,value]` pairs) |
| `type` | any | text: `numb text bool list map function library nul` |
| `is_numb` `is_text` `is_bool` `is_list` `is_map` `is_nul` | any | bool |

```
use convert
show text(total: ) joined with call convert.text(numb(42))
show call convert.numb(text(3.5)) plus numb(1)
show call convert.type(list())
```

---

## time

| Function | Args | Returns |
|---|---|---|
| `now` | — | numb, seconds since Unix epoch |
| `ms` | — | numb, milliseconds since epoch |
| `sleep` | milliseconds | `nul()` |
| `since` | earlier `now` value | numb, elapsed seconds |

```
use time
let(start) call time.now()
call time.sleep(numb(50))
show call time.since(let(start))
```

---

## file

| Function | Args | Returns |
|---|---|---|
| `read` | path | text |
| `write` | path, text | `nul()` (overwrites) |
| `append` | path, text | `nul()` (creates if missing) |
| `exists` | path | bool |
| `delete` | path | `nul()` |
| `lines` | path | list of text |
| `entries` | folder | list of names, sorted |
| `make_dir` | path | `nul()` (creates parents) |
| `size` | path | numb, bytes |

```
use file
call file.write(text(out.txt), text(hello\n))
call file.append(text(out.txt), text(world\n))
show call file.lines(text(out.txt))
```

Paths are relative to the process working directory. Every failure is a catchable error.

---

## random

| Function | Args | Returns |
|---|---|---|
| `float` | — | numb in `[0, 1)` |
| `between` | low, high | whole numb, inclusive |
| `pick` | list | one item |
| `shuffle` | list | new shuffled list |
| `seed` | numb | `nul()` — makes runs reproducible |

```
use random
call random.seed(numb(42))
show call random.between(numb(1), numb(6))
show call random.pick(list(text(a), text(b), text(c)))
```

---

## sys

| Function | Args | Returns |
|---|---|---|
| `args` | — | list of text from `--args` |
| `env` | name | text, or `nul()` |
| `exit` | code | never returns |
| `platform` | — | text: `windows` / `linux` / `macos` |
| `version` | — | text |
| `cwd` | — | text |
| `modules` | — | list of available library names |

```
use sys
use list
let(a) call sys.args()
if so call list.length(let(a)) is bigger than numb(0)
    show let(a) at numb(0)
end if
```

---

## json

| Function | Args | Returns |
|---|---|---|
| `parse` | text | map / list / numb / text / bool / `nul()` |
| `stringify` | value [, pretty] | text |

```
use json
let(m) call json.parse(text({"name": "Ada", "age": 36}))
show let(m) at text(name)
show call json.stringify(let(m), tru(y))
```
## task

Concurrency: channels and isolated workers. Workers share no mutable state.

| Function | Args | Returns |
|---|---|---|
| `channel` | — | numb handle |
| `send` | channel, value | `nul()` (errors if closed) |
| `recv` | channel | value; blocks; `nul()` when closed and empty |
| `try_recv` | channel | value or `nul()` immediately |
| `close` | channel | `nul()` |
| `is_closed` | channel | bool |
| `len` | channel | numb queued |
| `spawn` | function name (text), args (list) | worker handle |
| `join` | worker handle | bool (finished cleanly) |

```
use task
let(ch) call task.channel()
call task.send(let(ch), numb(1))
show call task.recv(let(ch))
```

`spawn` is interpreter-only — not available in AOT binaries or WASM.

Functions and libraries cannot be serialised; non-finite numbers become `null`.
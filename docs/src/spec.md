# Specification

This page mirrors the authoritative [`SPEC.md`](https://github.com/HydraV-70/hydrav/blob/main/SPEC.md)
in the repository. Version **0.2**, status **frozen**: any program valid here must run
unchanged on every 0.x release.

## 1. Grammar

```ebnf
program     = { statement } ;
comment     = "//" { any_char - newline } ;
ident       = ( letter | "_" ) { letter | digit | "_" } ;

number      = "numb(" [ "-" | "+" ] digit { digit } [ "." digit { digit } ] ")" ;
text        = "text(" { escape | any_char - ")" - newline } ")" ;
escape      = "\" ( "n" | "t" | "r" | "\" | "(" | ")" ) ;
bool        = "tru(y)" | "fal(n)" ;
nothing     = "nul()" ;
variable    = "let(" ident ")" ;
list_lit    = "list(" [ expr { "," expr } ] ")" ;
map_lit     = "map(" [ expr "to" expr { "," expr "to" expr } ] ")" ;

statement   = let_stmt | set_stmt | show_stmt | use_stmt | if_stmt
            | repeat_stmt | repeat_with | conloop_stmt | make_stmt
            | return_stmt | stop_stmt | skip_stmt | try_stmt | fail_stmt | expr_stmt ;

let_stmt    = "let(" ident ")" [ "=" ] [ expr ] ;
set_stmt    = "set" ( variable | index_expr ) "to" expr ;
show_stmt   = "show" expr ;
use_stmt    = "use" ( ident | "script(" path ")"
                    | ( "python" | "js" | "node" | "rust" ) "(" package ")" [ "as" ident ] ) ;
if_stmt     = "if so" expr block { "if not so" expr block } [ "if not" block ] "end if" ;
repeat_stmt = "repeat" expr block "end repeat" ;
repeat_with = "repeat with" variable "from" expr "to" expr [ "step" expr ] block "end repeat" ;
conloop_stmt= "conloop" expr block "end conloop" ;
make_stmt   = "make" ident [ "with" variable { "," variable } ] block "end make" ;
return_stmt = "give back" [ expr ] ;
stop_stmt   = "stop" ;
skip_stmt   = "skip" ;
try_stmt    = "try" block "catch" variable block "end try" ;
fail_stmt   = "fail" expr ;
expr_stmt   = expr ;
block       = { statement } ;

expr        = or_expr ;
or_expr     = and_expr { "or else" and_expr } ;
and_expr    = not_expr { "and also" not_expr } ;
not_expr    = [ "not" ] cmp_expr ;
cmp_expr    = add_expr [ comparison add_expr ] ;
add_expr    = mul_expr { ( "plus" | "minus" | "joined with" ) mul_expr } ;
mul_expr    = unary_expr { ( "multiply" | "divided by" | "remainder of" ) unary_expr } ;
unary_expr  = [ "minus" ] index_expr ;
index_expr  = primary { "at" primary } ;
primary     = number | text | bool | nothing | variable | list_lit | map_lit
            | "ask" primary
            | "call" ident { "." ident } "(" [ expr { "," expr } ] ")"
            | "(" expr ")" ;
```

Statements are newline-separated; newlines inside `( … )` are ignored.

## 2. Precedence (low → high)

`or else` · `and also` · `not` · comparisons · `plus minus joined with` ·
`multiply divided by remainder of` · unary `minus` · `at`

Binary operators are left-associative; `and also` / `or else` short-circuit.

## 3. Types

`numb` (64-bit float) · `text` (UTF-8) · `bool` · `list` · `map` (text keys) ·
`function` · `library` · `nul`.

## 4. Typing rules

1. No implicit conversions.
2. Arithmetic requires `numb` operands; `joined with` requires `text` operands.
3. Conditions require `bool`.
4. Ordering comparisons require two `numb` or two `text`.
5. Equality accepts any types; different types are never equal.
6. Division or remainder by `numb(0)` is an error, never `inf`.
7. `at` requires a whole non-negative `numb` for list/text, `text` for map.

## 5. Evaluation

- Top-to-bottom execution; blocks delimited by `end <kind>`.
- Only `make` creates a scope; `if`, loops and `try` share the enclosing scope.
- Assignment updates the nearest existing binding, else defines locally.
- Functions are closures; lists and maps have reference semantics.
- Arguments evaluate left to right.
- `give back` unwinds to the call; `stop` / `skip` unwind to the loop.

## 6. Errors

All runtime errors are catchable with `try` / `catch`; the bound value is the message text.
`fail` raises one. Static errors are reported before execution.

## 7. Limits

| Limit | Default |
|---|---|
| Call depth | 400 |
| Statement budget | unlimited (`--max-steps N`) |
| Bridge timeout | 5000 ms (`hydrav.json`, `--timeout`) |

## 8. Libraries

Built-ins: `math text list map convert time file random sys json`.
User modules via `use script(file.hv)`. Bridges via `use python|js|rust(...)`,
gated by `hydrav.json` or `--allow`.

## 9. Determinism tiers

- **Tier 0** — core only: deterministic, no FFI, no subprocess.
- **Tier 1** — plus audited native Rust modules.
- **Tier 2** — plus Python/JS bridges: capability-gated, not deterministic.

## 10. Versioning

`0.x`: syntax frozen, library may grow. `1.0`: full stability contract.
Breaking changes would ship behind an edition marker, never silently.

## 14. Additions in 0.3 (backward compatible)

### 14.1 Symbolic operator aliases
The following are lexically equivalent to their English forms, outside `text(...)`,
`numb(...)`, and comments:

`+` ≡ `plus` · `*` ≡ `multiply` · `%` ≡ `remainder of` ·
`==` ≡ `is equal to` · `!=` ≡ `is not equal to` · `>` ≡ `is bigger than` ·
`<` ≡ `is smaller than` · `>=` ≡ `is at least` · `<=` ≡ `is at most` ·
`&&` ≡ `and also` · `||` ≡ `or else`

`minus`, `divided by` and `joined with` have **no** symbolic form (unary-sign and
comment ambiguity).

### 14.2 Concurrency
The `task` module provides channels (numeric handles) and isolated workers.
Values cross channels as deep snapshots; no mutable state is shared. Worker
interleaving is unspecified; per-channel order is FIFO.
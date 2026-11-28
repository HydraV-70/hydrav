# Hydrav Language Specification — v0.2

**Status: frozen.** Any program valid under this specification must run unchanged on
every 0.x release. Additions are permitted; breaking changes are not.

---

## 1. Notation

EBNF: `{ x }` = zero or more, `[ x ]` = optional, `( a | b )` = choice, `"lit"` = literal text.

## 2. Lexical structure

```ebnf
program     = { statement } ;
comment     = "//" { any_char - newline } ;
newline     = "\n" ;
ident       = ( letter | "_" ) { letter | digit | "_" } ;
digit       = "0" … "9" ;
letter      = "A" … "Z" | "a" … "z" ;
```

* Statements are separated by newlines. Inside `( … )` newlines are ignored (implicit line joining).
* `//` starts a comment that runs to end of line. There are no block comments.
* Reserved words cannot be used as identifiers: `numb text tru fal nul let list map script
  show ask use call make with from to step repeat conloop stop skip try catch fail set at not
  plus minus multiply end if so`.

### 2.1 Literals

```ebnf
number   = "numb(" [ "-" | "+" ] digit { digit } [ "." digit { digit } ] ")" ;
text     = "text(" { text_char } ")" ;
text_char= escape | any_char - ")" - newline ;
escape   = "\" ( "n" | "t" | "r" | "\" | "(" | ")" ) ;
bool     = "tru(y)" | "fal(n)" ;
nothing  = "nul()" ;
list_lit = "list(" [ expr { "," expr } ] ")" ;
map_lit  = "map(" [ expr "to" expr { "," expr "to" expr } ] ")" ;
variable = "let(" ident ")" ;
```

* Unescaped `(` inside `text(…)` must be balanced; `)` always closes unless escaped as `\)`.
* A bare number such as `5` is **invalid**; it must be written `numb(5)`.
* Text requires no quote characters.

## 3. Statements

```ebnf
statement   = let_stmt | set_stmt | show_stmt | use_stmt | if_stmt
            | repeat_stmt | repeat_with | conloop_stmt | make_stmt
            | return_stmt | stop_stmt | skip_stmt | try_stmt | fail_stmt
            | expr_stmt ;

let_stmt    = "let(" ident ")" [ "=" ] [ expr ] ;
set_stmt    = "set" lvalue "to" expr ;
lvalue      = variable | index_expr ;
show_stmt   = "show" expr ;
use_stmt    = "use" ( ident
                    | "script(" path ")"
                    | runtime "(" package ")" [ "as" ident ] ) ;
runtime     = "python" | "js" | "node" | "rust" ;
if_stmt     = "if so" expr block
              { "if not so" expr block }
              [ "if not" block ] "end if" ;
repeat_stmt = "repeat" expr block "end repeat" ;
repeat_with = "repeat with" variable "from" expr "to" expr [ "step" expr ]
              block "end repeat" ;
conloop_stmt= "conloop" expr block "end conloop" ;
make_stmt   = "make" ident [ "with" variable { "," variable } ] block "end make" ;
return_stmt = "give back" [ expr ] ;
stop_stmt   = "stop" ;
skip_stmt   = "skip" ;
try_stmt    = "try" block "catch" variable block "end try" ;
fail_stmt   = "fail" expr ;
expr_stmt   = expr ;
block       = { statement } ;
```

* `let(x)` followed by an expression on the same line **assigns**; alone it **reads**.
* `stop` and `skip` are only legal inside `repeat`, `repeat with` or `conloop`.
* `give back` is only legal inside `make`. With no expression it returns `nul()`.

## 4. Expressions

```ebnf
expr        = or_expr ;
or_expr     = and_expr { "or else" and_expr } ;
and_expr    = not_expr { "and also" not_expr } ;
not_expr    = [ "not" ] cmp_expr ;
cmp_expr    = add_expr [ comparison add_expr ] ;
comparison  = "is equal to" | "is not equal to" | "is bigger than"
            | "is smaller than" | "is at least" | "is at most" ;
add_expr    = mul_expr { ( "plus" | "minus" | "joined with" ) mul_expr } ;
mul_expr    = unary_expr { ( "multiply" | "divided by" | "remainder of" ) unary_expr } ;
unary_expr  = [ "minus" ] index_expr ;
index_expr  = primary { "at" primary } ;
primary     = number | text | bool | nothing | variable | list_lit | map_lit
            | ask_expr | call_expr | "(" expr ")" ;
ask_expr    = "ask" primary ;
call_expr   = "call" ident { "." ident } "(" [ expr { "," expr } ] ")" ;
```

### 4.1 Precedence (low → high)

| Level | Operators | Associativity |
|---|---|---|
| 1 | `or else` | left, short-circuit |
| 2 | `and also` | left, short-circuit |
| 3 | `not` (prefix) | — |
| 4 | `is equal to` `is not equal to` `is bigger than` `is smaller than` `is at least` `is at most` | non-chaining |
| 5 | `plus` `minus` `joined with` | left |
| 6 | `multiply` `divided by` `remainder of` | left |
| 7 | unary `minus` | — |
| 8 | `at` | left |

`numb(2) plus numb(3) multiply numb(4)` evaluates to `numb(14)`.

## 5. Value model

| Type | Written | Notes |
|---|---|---|
| `numb` | `numb(3.5)` | 64-bit float; printed without trailing `.0` |
| `text` | `text(hello)` | UTF-8, immutable |
| `bool` | `tru(y)` / `fal(n)` | |
| `list` | `list(…)` | ordered, mutable, reference semantics |
| `map` | `map(k to v)` | text keys, sorted, mutable, reference semantics |
| `function` | via `make` | closure |
| `library` | via `use` | namespace |
| `nul` | `nul()` | absence of a value |

## 6. Typing rules (strict)

1. No implicit conversions anywhere.
2. `plus minus multiply divided by remainder of` require `numb` on both sides.
3. `joined with` requires `text` on both sides.
4. Conditions (`if so`, `if not so`, `conloop`, `and also`, `or else`, `not`) require `bool`.
5. Ordering comparisons require two `numb` or two `text` values.
6. `is equal to` / `is not equal to` accept any types; different types are never equal.
7. `divided by` or `remainder of` with `numb(0)` on the right is a runtime error, never `inf`.
8. `at` on `list`/`text` requires a whole, non-negative `numb`; on `map` requires `text`.

## 7. Evaluation semantics

* Statements execute top to bottom. Blocks are delimited by `end <kind>`.
* **Only `make` introduces a new scope.** `if`, `repeat`, `conloop`, `try` share the enclosing scope.
* Assignment updates an existing binding in the nearest enclosing scope, otherwise creates one locally.
* Functions are closures capturing their defining environment; arguments are passed by value,
  lists and maps by reference.
* `repeat with` binds its counter in the enclosing scope; after normal completion the counter
  holds the first value that failed the bound test.
* `give back` unwinds to the enclosing function call. `stop`/`skip` unwind to the enclosing loop.
* Evaluation order of arguments is left to right.

## 8. Errors

* Every runtime error is a value catchable by `try` / `catch`; the caught binding is `text`
  containing the message.
* `fail <expr>` raises an error whose message is the displayed value.
* Static errors (unknown name, wrong arity, `stop` outside a loop, …) are reported before execution.

## 9. Limits

| Limit | Default | Configurable |
|---|---|---|
| Call depth | 400 | no |
| Statement budget | unlimited | `--max-steps N` |
| Bridge call timeout | 5000 ms | `hydrav.json`, `--timeout` |
| Value nesting for display / JSON | 16 / 64 | no |

## 10. Library model

* Built-ins: `math text list map convert time file random sys json`.
* User modules: `use script(name.hv)` exposes that file's functions as `call name.fn(...)`.
* Bridges: `use python(pkg)`, `use js(pkg)`, `use rust(module)`, optional `as alias`.
* A script may only use bridge packages listed in `hydrav.json` `allow`, or granted with
  `--allow runtime:package`. A script cannot grant itself permissions.

## 11. Determinism tiers

| Tier | Build | Guarantees |
|---|---|---|
| 0 | core, no features, no manifest | no FFI, no subprocess, deterministic, statically checked |
| 1 | + audited native Rust modules | Tier 0 plus vetted native code |
| 2 | + Python/JS bridges | capability-gated, timeout-killed, **not** deterministic |

Safety-critical code must be built and run at Tier 0 or 1.

## 12. Conformance

An implementation conforms if it: accepts every program in this grammar; enforces §6;
implements §7 scoping and evaluation order; reports errors per §8; and respects §9 limits.

## 13. Versioning

`0.x` — syntax frozen, standard library may grow. `1.0` — full stability contract.
Programs are never silently reinterpreted; any future breaking change ships behind an edition marker.
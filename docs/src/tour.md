# Language tour

The whole language on one page, by example.

## Literals

```
numb(10)   numb(3.5)   numb(-2)
text(hello world)      text(a \(b\) c)      text(line one\nline two)
tru(y)     fal(n)      nul()
list(numb(1), numb(2), numb(3))
map(text(name) to text(Ada), text(age) to numb(36))
```

Text escapes: `\n` `\t` `\r` `\\` `\(` `\)`. A bare `5` is invalid — write `numb(5)`.

## Variables

```
let(x) numb(5)          // create or update
let(x) = numb(5)        // same, '=' is optional
let(x)                  // read
set let(x) to numb(9)
set let(xs) at numb(0) to numb(7)
set let(m) at text(key) to text(value)
```

## Operators

```
plus   minus   multiply   divided by   remainder of
joined with
is equal to   is not equal to   is bigger than   is smaller than
is at least   is at most
and also   or else   not
at
minus numb(5)           // unary
```

Precedence, low → high:
`or else` · `and also` · `not` · comparisons · `plus minus joined with` ·
`multiply divided by remainder of` · unary `minus` · `at`

## Output and input

```
show text(hello)
show let(x)
let(answer) ask text(Your name? )
```

## Decisions

```
if so cond
    ...
end if

if so cond1
    ...
if not so cond2
    ...
if not
    ...
end if
```

## Loops

```
repeat numb(3)
    ...
end repeat

repeat with let(i) from numb(1) to numb(10)
    ...
end repeat

repeat with let(i) from numb(10) to numb(1) step numb(-1)
    ...
end repeat

conloop cond
    ...
end conloop
```

`stop` leaves the loop, `skip` starts the next iteration. Both are loop-only.

## Functions

```
make add with let(a), let(b)
    give back let(a) plus let(b)
end make

make shout
    show text(HELLO)
end make

call add(numb(1), numb(2))
call shout()
give back            // returns nul()
```

Functions are closures; only `make` creates a new scope.

## Libraries

```
use math
call math.sqrt(numb(16))

use script(helpers.hv)
call helpers.double(numb(21))

use python(numpy) as np
call np.linalg.solve(let(a), let(b))

use js(lodash) as _
call _.chunk(let(xs), numb(2))

use rust(regex)
call regex.is_match(text(\d+), let(s))
```

## Errors

```
try
    ...
catch let(err)
    show let(err)
end try

fail text(the sensor did not answer)
```

## Comments and files

```
// a comment runs to the end of the line
```

Source files use the `.hv` extension.

## CLI

```sh
hydrav run app.hv                 # run
hydrav app.hv                     # same
hydrav check app.hv               # static check only
hydrav highlight app.hv           # print in colour
hydrav ast app.hv                 # dump the parsed program
hydrav repl                       # interactive shell
hydrav new my_project             # starter project
hydrav version
```

Flags: `--args a b c`, `--allow python:numpy`, `--workers <dir>`,
`--timeout <ms>`, `--max-steps N`.

## Typing rules you will meet

| Rule | Consequence |
|---|---|
| No implicit conversion | `numb(1) joined with text(a)` errors — use `convert.text` |
| Conditions must be bool | `if so numb(1)` errors — compare first |
| No division by zero | `numb(1) divided by numb(0)` errors, catchable |
| Indices start at 0 | `let(xs) at numb(0)` is the first item |
| Map keys are text | `let(m) at text(key)` |
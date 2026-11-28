# Introduction

**Hydrav is a programming language that reads like instructions.**

```
let(name) ask text(What is your name? )
show text(Hello ) joined with let(name)

if so let(name) is equal to text()
    show text(you did not type anything)
end if
```

It runs on a small, fast interpreter written in Rust, and it can borrow the
Rust, Python and JavaScript ecosystems when you need them.

## Install

Download a binary from the [Releases page](https://github.com/HydraV-70/hydrav/releases), or:

```sh
cargo install hydrav
```

Check it worked:

```sh
hydrav version
hydrav repl
```

## Your first program

Create `hello.hv`:

```
let(name) text(world)
show text(Hello ) joined with let(name)
show numb(2) plus numb(3) multiply numb(4)
```

Run it:

```sh
hydrav run hello.hv
```

Output:

```
Hello world
14
```

## The five ideas behind Hydrav

**1. Every construct is an English phrase.**
`if so`, `repeat with`, `is bigger than`, `joined with`, `give back`. You can read a
Hydrav program aloud and a non-programmer will follow the logic.

**2. Values announce their type.**
`numb(10)`, `text(hello)`, `tru(y)`, `fal(n)`, `nul()`. There is never a question about
what a literal is, and no quote characters to forget.

**3. Strict, not clever.**
No implicit conversions. `numb(1) joined with text(a)` is an error, not a guess.
Conditions must be real booleans. Dividing by zero is an error, not infinity.
The language refuses to invent behaviour you did not ask for.

**4. Errors speak plainly.**

```
hydrav error: I do not know `total`
  --> app.hv:4:9
   |
 4 |     show let(total)
   |          ^^^^^^^^^^
   |
   = help: create it first: let(total) numb(0)
```

**5. Lightweight core, optional power.**
The default build has zero dependencies. Bridges to Python and Node add no weight to
the binary at all — they are separate processes. Rust crates are opt-in per feature.

## What Hydrav is good for

- Automation and scripts that other people must read and trust
- Glue between files, data, services and hardware
- Teaching programming without syntax friction
- Prototyping control logic before porting to a certified build

## What Hydrav is not

- Not a replacement for Rust in hot loops — call Rust instead (`use rust(...)`)
- Not a natural-language AI parser — the English is a fixed, unambiguous vocabulary
- Not a certified real-time system when bridges are enabled (see [ecosystems](./ecosystems.md))

## Where to go next

- New to programming → [Tutorial](./tutorial.md)
- Already code in another language → [Language tour](./tour.md)
- Looking for a specific function → [Standard library](./stdlib.md)
- Want a working recipe → [Cookbook](./cookbook.md)
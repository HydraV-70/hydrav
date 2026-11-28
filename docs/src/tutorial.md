# Tutorial

Twelve short steps. Every snippet runs in `hydrav repl` or in a `.hv` file.

## 1. Values

```
show numb(42)
show numb(3.5)
show text(hello world)
show tru(y)
show fal(n)
show nul()
```

Text needs no quotes. Everything up to the closing `)` is the text, spaces included.

## 2. Variables

```
let(age) numb(21)
let(city) text(Addis Ababa)
show let(age)
show let(city)
```

`let(x) <value>` creates or updates. `let(x)` on its own reads.

```
let(age) let(age) plus numb(1)
show let(age)          // 22
```

## 3. Arithmetic and text

```
show numb(2) plus numb(3) multiply numb(4)     // 14
show (numb(2) plus numb(3)) multiply numb(4)   // 20
show numb(17) remainder of numb(5)             // 2
show text(Hello ) joined with text(world)      // Hello world
```

`multiply`, `divided by` and `remainder of` bind tighter than `plus` and `minus`.

Numbers do not silently become text:

```
use convert
show text(age: ) joined with call convert.text(let(age))
```

## 4. Asking the user

```
let(name) ask text(What is your name? )
show text(Hello ) joined with let(name)
```

`ask` always returns text. Convert it if you need a number:

```
use convert
let(answer) ask text(Pick a numb: )
let(n) call convert.numb(let(answer))
show let(n) multiply numb(2)
```

## 5. Decisions

```
if so let(age) is at least numb(18)
    show text(adult)
if not
    show text(minor)
end if
```

Add middle cases with `if not so`:

```
if so let(age) is at least numb(65)
    show text(senior)
if not so let(age) is at least numb(18)
    show text(adult)
if not
    show text(child)
end if
```

Combine conditions:

```
if so let(age) is at least numb(18) and also not let(city) is equal to text()
    show text(registered adult)
end if
```

## 6. Loops

Fixed count:

```
repeat numb(3)
    show text(push up!)
end repeat
```

Counting:

```
repeat with let(i) from numb(1) to numb(5)
    show let(i)
end repeat

repeat with let(i) from numb(10) to numb(0) step numb(-2)
    show let(i)
end repeat
```

While a condition holds:

```
let(n) numb(0)
conloop let(n) is smaller than numb(5)
    let(n) let(n) plus numb(1)
end conloop
```

`skip` jumps to the next iteration, `stop` leaves the loop:

```
repeat with let(i) from numb(1) to numb(10)
    if so let(i) remainder of numb(2) is equal to numb(0)
        skip
    end if
    if so let(i) is bigger than numb(7)
        stop
    end if
    show let(i)          // 1 3 5 7
end repeat
```

## 7. Lists

```
use list
let(scores) list(numb(90), numb(75), numb(88))
show let(scores)                  // [90, 75, 88]
show let(scores) at numb(0)       // 90  (counting starts at 0)
show call list.length(let(scores))

call list.push(let(scores), numb(100))
set let(scores) at numb(1) to numb(80)
show call list.sum(let(scores))
```

Walk a list:

```
repeat with let(i) from numb(0) to numb(call list.length(let(scores)) minus numb(1))
    show let(scores) at let(i)
end repeat
```

## 8. Maps

```
use map
let(person) map(text(name) to text(Ada), text(age) to numb(36))
show let(person) at text(name)
show call map.keys(let(person))

set let(person) at text(age) to numb(37)
call map.set(let(person), text(city), text(London))
show call map.length(let(person))
```

Check before reading:

```
if so call map.has(let(person), text(email))
    show let(person) at text(email)
if not
    show text(no email stored)
end if
```

## 9. Functions

```
make greet with let(who)
    give back text(Hello ) joined with let(who)
end make

show call greet(text(world))
```

Several parameters, and recursion:

```
make factorial with let(n)
    if so let(n) is at most numb(1)
        give back numb(1)
    end if
    give back let(n) multiply call factorial(let(n) minus numb(1))
end make

show call factorial(numb(6))     // 720
```

A function with no `give back` returns `nul()`.

## 10. Libraries

```
use math
use text
show call math.sqrt(numb(144))          // 12
show call text.upper(text(hydrav))      // HYDRAV
show call math.round(call math.pi multiply numb(100)) 
```

Your own file is a library too. `helpers.hv`:

```
make double with let(x)
    give back let(x) multiply numb(2)
end make
```

`main.hv`:

```
use script(helpers.hv)
show call helpers.double(numb(21))      // 42
```

## 11. When things go wrong

```
try
    show numb(1) divided by numb(0)
catch let(err)
    show text(problem: ) joined with let(err)
end try
```

Raise your own:

```
make withdraw with let(balance), let(amount)
    if so let(amount) is bigger than let(balance)
        fail text(not enough money)
    end if
    give back let(balance) minus let(amount)
end make

try
    show call withdraw(numb(50), numb(80))
catch let(err)
    show let(err)
end try
```

## 12. Files

```
use file
use text
use convert

call file.write(text(notes.txt), text(first line\nsecond line\n))
let(rows) call file.lines(text(notes.txt))
show call text.join(let(rows), text( | ))
show call convert.text(call file.size(text(notes.txt))) joined with text( bytes)
```

## Exercises

1. Print the 7-times table from 1 to 12 using `repeat with`.
2. Write `make is_even with let(n)` returning `tru(y)` / `fal(n)`.
3. Read a file of numbers, one per line, and print the largest using `list.max`.
4. Build a guess-the-number game with `random.between` and `conloop`.

Next: [Language tour](./tour.md) for the complete syntax, or the
[Cookbook](./cookbook.md) for ready-made recipes.
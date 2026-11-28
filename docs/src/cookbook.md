# Cookbook

Working recipes. Each one is complete — save it as a `.hv` file and run it.

## Sum a column of numbers in a file

```
// sum.hv — one number per line
use file
use list
use convert

if so not call file.exists(text(nums.txt))
    call file.write(text(nums.txt), text(3\n4\n5\n))
end if

let(rows) call file.lines(text(nums.txt))
let(total) numb(0)
repeat with let(i) from numb(0) to numb(call list.length(let(rows)) minus numb(1))
    let(total) let(total) plus call convert.numb(let(rows) at let(i))
end repeat
show text(total: ) joined with call convert.text(let(total))
```

## Search a log file

```
// grep.hv — hydrav run grep.hv --args app.log ERROR
use file
use list
use text
use sys
use convert

let(a) call sys.args()
if so call list.length(let(a)) is smaller than numb(2)
    show text(usage: --args <file> <keyword>)
    call sys.exit(numb(1))
end if

let(rows) call file.lines(let(a) at numb(0))
let(word) let(a) at numb(1)
let(hits) numb(0)

repeat with let(i) from numb(0) to numb(call list.length(let(rows)) minus numb(1))
    let(line) let(rows) at let(i)
    if so call text.contains(let(line), let(word))
        let(hits) let(hits) plus numb(1)
        show call convert.text(let(i) plus numb(1)) joined with text(: ) joined with let(line)
    end if
end repeat
show call convert.text(let(hits)) joined with text( matching lines)
```

> `stop` and `skip` only work inside loops. To end a program early use `call sys.exit(numb(0))`.

## Count word frequency

```
// words.hv
use file
use text
use list
use map
use convert

let(body) call file.read(text(article.txt))
let(words) call text.split(call text.lower(let(body)), text( ))
let(counts) map()

repeat with let(i) from numb(0) to numb(call list.length(let(words)) minus numb(1))
    let(w) call text.trim(let(words) at let(i))
    if so call text.length(let(w)) is bigger than numb(0)
        call map.set(let(counts), let(w), call map.get(let(counts), let(w), numb(0)) plus numb(1))
    end if
end repeat

let(keys) call map.keys(let(counts))
repeat with let(i) from numb(0) to numb(call list.length(let(keys)) minus numb(1))
    let(k) let(keys) at let(i)
    show let(k) joined with text(: ) joined with call convert.text(call map.get(let(counts), let(k)))
end repeat
```

## Read and write JSON config

```
// config.hv
use file
use json
use map
use convert

let(path) text(config.json)
if so not call file.exists(let(path))
    call file.write(let(path), call json.stringify(map(text(port) to numb(8080), text(debug) to fal(n)), tru(y)))
end if

let(cfg) call json.parse(call file.read(let(path)))
show text(port: ) joined with call convert.text(call map.get(let(cfg), text(port), numb(80)))
call map.set(let(cfg), text(debug), tru(y))
call file.write(let(path), call json.stringify(let(cfg), tru(y)))
```

## Retry a failing operation

```
// retry.hv
use random
use convert

make flaky with let(attempt)
    if so let(attempt) is smaller than numb(3)
        fail text(not ready yet)
    end if
    give back text(connected)
end make

let(tries) numb(0)
let(done) fal(n)
conloop not let(done) and also let(tries) is smaller than numb(5)
    let(tries) let(tries) plus numb(1)
    try
        show call flaky(let(tries))
        let(done) tru(y)
    catch let(err)
        show text(attempt ) joined with call convert.text(let(tries)) joined with text(: ) joined with let(err)
    end try
end conloop
```

## A reusable module

`geometry.hv`:
```
use math

make area_circle with let(r)
    give back call math.pi multiply let(r) multiply let(r)
end make

make hypotenuse with let(a), let(b)
    give back call math.hypot(let(a), let(b))
end make
```

`main.hv`:
```
use script(geometry.hv)
use convert
show call convert.text(call geometry.area_circle(numb(2)))
show call convert.text(call geometry.hypotenuse(numb(3), numb(4)))
```

## Guess the number

```
// guess.hv
use random
use convert

let(secret) call random.between(numb(1), numb(20))
let(tries) numb(0)
let(won) fal(n)

conloop not let(won) and also let(tries) is smaller than numb(5)
    let(guess) call convert.numb(ask text(Guess 1..20: ))
    let(tries) let(tries) plus numb(1)
    if so let(guess) is equal to let(secret)
        show text(correct!)
        let(won) tru(y)
    if not so let(guess) is smaller than let(secret)
        show text(higher)
    if not
        show text(lower)
    end if
end conloop

if so not let(won)
    show text(it was ) joined with call convert.text(let(secret))
end if
```

## PID controller simulation

```
// pid.hv
use math
use convert

let(target) numb(100)
let(altitude) numb(0)
let(speed) numb(0)
let(integral) numb(0)
let(last) numb(0)
let(dt) numb(0.1)

repeat with let(k) from numb(1) to numb(40)
    let(error) let(target) minus let(altitude)
    let(integral) let(integral) plus let(error) multiply let(dt)
    let(deriv) let(error) minus let(last) divided by let(dt)
    let(thrust) numb(0.9) multiply let(error) plus numb(0.05) multiply let(integral) plus numb(0.4) multiply let(deriv)
    let(thrust) call math.clamp(let(thrust), numb(-20), numb(30))
    let(speed) let(speed) plus let(thrust) multiply let(dt) minus numb(0.2) multiply let(speed)
    let(altitude) let(altitude) plus let(speed) multiply let(dt)
    let(last) let(error)
    if so let(k) remainder of numb(10) is equal to numb(0)
        show call convert.text(call math.round(let(altitude)))
    end if
end repeat
```

## Linear algebra with Python

```
// solve.hv — needs: pip install numpy
use python(numpy) as np
use convert
let(a) list(list(numb(3), numb(1)), list(numb(1), numb(2)))
let(b) list(numb(9), numb(8))
show call convert.text(call np.linalg.solve(let(a), let(b)))
```

## Generate a static site

```
// site.hv
use file
use list
use text

make page with let(title)
    give back text(<h1>) joined with let(title) joined with text(</h1>\n<p>made with Hydrav</p>)
end make

call file.make_dir(text(site))
let(pages) list(text(Home), text(About))
repeat with let(i) from numb(0) to numb(call list.length(let(pages)) minus numb(1))
    let(p) let(pages) at let(i)
    call file.write(text(site/) joined with call text.lower(let(p)) joined with text(.html), call page(let(p)))
end repeat
show text(site written)
```

## Habits that keep Hydrav programs clean

- Convert explicitly: `call convert.text(...)` at every numb→text boundary.
- Guard map reads with `map.get(m, key, default)` instead of `at`.
- Wrap anything that can fail (files, parsing, bridges) in `try` / `catch`.
- Send whole lists to a bridge once, never item by item in a loop.
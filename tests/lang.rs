use hydrav::{check_source, run_with_io};

fn out(src: &str) -> String {
    let (o, res) = run_with_io(src, "", vec![]);
    if let Err(e) = res { panic!("unexpected error: {}\n{}", e.message, o); }
    o
}
fn err(src: &str) -> String {
    let (_, res) = run_with_io(src, "", vec![]);
    match res { Ok(()) => panic!("expected an error"), Err(e) => e.message }
}

#[test]
fn numbers_and_math() {
    assert_eq!(out("show numb(2) plus numb(3) multiply numb(4)"), "14\n");
    assert_eq!(out("show (numb(2) plus numb(3)) multiply numb(4)"), "20\n");
    assert_eq!(out("show numb(17) remainder of numb(5)"), "2\n");
    assert_eq!(out("show numb(7) divided by numb(2)"), "3.5\n");
    assert_eq!(out("show minus numb(5) plus numb(2)"), "-3\n");
}

#[test]
fn text_and_bools() {
    assert_eq!(out("show text(hello) joined with text( world)"), "hello world\n");
    assert_eq!(out("show tru(y) and also fal(n)"), "fal(n)\n");
    assert_eq!(out("show tru(y) or else fal(n)"), "tru(y)\n");
    assert_eq!(out("show not fal(n)"), "tru(y)\n");
    assert_eq!(out("show text(a (b) c)"), "a (b) c\n");
}

#[test]
fn variables_and_set() {
    assert_eq!(out("let(x) numb(10)\nlet(x) let(x) plus numb(5)\nshow let(x)"), "15\n");
    assert_eq!(out("let(x) numb(1)\nset let(x) to numb(9)\nshow let(x)"), "9\n");
}

#[test]
fn decisions() {
    let a = "let(x) numb(5)\nif so let(x) is bigger than numb(3)\nshow text(big)\nif not\nshow text(small)\nend if";
    assert_eq!(out(a), "big\n");
    let b = "let(x) numb(1)\nif so let(x) is bigger than numb(3)\nshow text(big)\nif not so let(x) is equal to numb(1)\nshow text(one)\nif not\nshow text(other)\nend if";
    assert_eq!(out(b), "one\n");
}

#[test]
fn loops() {
    assert_eq!(out("repeat numb(3)\nshow text(hi)\nend repeat"), "hi\nhi\nhi\n");
    assert_eq!(out("let(s) numb(0)\nrepeat with let(i) from numb(1) to numb(5)\nlet(s) let(s) plus let(i)\nend repeat\nshow let(s)"), "15\n");
    assert_eq!(out("let(n) numb(0)\nconloop let(n) is smaller than numb(3)\nlet(n) let(n) plus numb(1)\nend conloop\nshow let(n)"), "3\n");
    assert_eq!(out("repeat with let(i) from numb(1) to numb(6)\nif so let(i) is equal to numb(3)\nskip\nend if\nif so let(i) is equal to numb(5)\nstop\nend if\nshow let(i)\nend repeat"), "1\n2\n4\n");
}

#[test]
fn functions_and_recursion() {
    assert_eq!(out("make add with let(a), let(b)\ngive back let(a) plus let(b)\nend make\nshow call add(numb(2), numb(3))"), "5\n");
    let fact = "make f with let(n)\nif so let(n) is at most numb(1)\ngive back numb(1)\nend if\ngive back let(n) multiply call f(let(n) minus numb(1))\nend make\nshow call f(numb(5))";
    assert_eq!(out(fact), "120\n");
}

#[test]
fn collections() {
    assert_eq!(out("let(xs) list(numb(1), numb(2))\nshow let(xs)"), "[1, 2]\n");
    assert_eq!(out("let(xs) list(numb(1), numb(2))\nshow let(xs) at numb(1)"), "2\n");
    assert_eq!(out("let(m) map(text(a) to numb(1))\nshow let(m) at text(a)"), "1\n");
    assert_eq!(out("use list\nlet(xs) list(numb(3), numb(1))\nshow call list.sort(let(xs))"), "[1, 3]\n");
    assert_eq!(out("let(xs) list(numb(1))\nset let(xs) at numb(0) to numb(7)\nshow let(xs)"), "[7]\n");
}

#[test]
fn libraries() {
    assert_eq!(out("use math\nshow call math.sqrt(numb(16))"), "4\n");
    assert_eq!(out("use text\nshow call text.upper(text(abc))"), "ABC\n");
    assert_eq!(out("use convert\nshow text(n=) joined with call convert.text(numb(4))"), "n=4\n");
    assert_eq!(out("use json\nlet(m) call json.parse(text({\"a\": 1}))\nshow let(m) at text(a)"), "1\n");
    assert_eq!(out("use json\nshow call json.stringify(map(text(a) to numb(1)))"), "{\"a\":1}\n");
}

#[test]
fn input_and_try() {
    let (o, res) = run_with_io("let(n) ask text(name? )\nshow text(hi ) joined with let(n)", "Ada\n", vec![]);
    assert!(res.is_ok());
    assert_eq!(o, "name? hi Ada\n");
    assert_eq!(out("try\nfail text(boom)\ncatch let(e)\nshow let(e)\nend try"), "boom\n");
    assert_eq!(out("try\nshow numb(1) divided by numb(0)\ncatch let(e)\nshow let(e)\nend try"),
        "you cannot use divided by with numb(0)\n");
}

#[test]
fn static_errors() {
    assert!(err("show let(missing)").contains("I do not know"));
    assert!(err("show call math.sqrt(numb(4))").contains("use math"));
    assert!(err("use math\nshow call math.sqrt()").contains("needs 1 value"));
    assert!(err("stop").contains("inside repeat"));
    assert!(err("give back numb(1)").contains("inside a make"));
    assert!(err("show 5").contains("write numb(5)"));
    assert!(check_source("repeat numb(2)\nshow text(x)\nend repeat").is_ok());
    assert!(check_source("repeat numb(2)\nshow text(x)\n").is_err());
}

#[test]
fn runtime_type_safety() {
    assert!(err("show numb(1) joined with text(a)").contains("needs text"));
    assert!(err("if so numb(1)\nshow text(x)\nend if").contains("tru(y)"));
    assert!(err("show numb(1) divided by numb(0)").contains("numb(0)"));
    assert!(err("let(xs) list(numb(1))\nshow let(xs) at numb(9)").contains("no item"));
}

#[test]
fn comments_and_blank_lines() {
    assert_eq!(out("// a comment\n\nshow numb(1) // trailing\n"), "1\n");
}
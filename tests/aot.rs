#[test]
fn transpiles_arithmetic() {
    let src = "show numb(2) + numb(3) * numb(4)\n";
    let prog = hydrav::parser::parse(src).unwrap();
    let rust = hydrav::codegen::transpile(&prog).unwrap();
    assert!(rust.contains("rt::mul"));
    assert!(rust.contains("rt::add"));
    assert!(rust.contains("rt::show"));
}

#[test]
fn transpiles_functions() {
    let src = "make double with let(a)\n    give back let(a) multiply numb(2)\nend make\nshow call double(numb(21))\n";
    let prog = hydrav::parser::parse(src).unwrap();
    let rust = hydrav::codegen::transpile(&prog).unwrap();
    assert!(rust.contains("fn hv_double"));
    assert!(rust.contains("hv_double(&env"));
}

#[test]
fn transpiles_loops_and_conditions() {
    let src = "repeat with let(i) from numb(1) to numb(3)\n    if so let(i) is equal to numb(2)\n        show let(i)\n    end if\nend repeat\n";
    let prog = hydrav::parser::parse(src).unwrap();
    let rust = hydrav::codegen::transpile(&prog).unwrap();
    assert!(rust.contains("while"));
    assert!(rust.contains("if rt::as_bool"));
}
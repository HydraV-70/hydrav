use hydrav::formatter::{format, Style};

fn round_trip(src: &str) {
    let a = format(src, Style::English).expect("format failed");
    let b = format(&a, Style::English).expect("re-format failed");
    assert_eq!(a, b, "formatter is not idempotent on:\n{}\n--- first ---\n{}\n--- second ---\n{}", src, a, b);
}

#[test]
fn preserves_comments() {
    let src = "// header\nlet(x) numb(1)\n// before show\nshow let(x)\n";
    let out = format(src, Style::English).unwrap();
    assert!(out.contains("// header"));
    assert!(out.contains("// before show"));
}

#[test]
fn indents_blocks() {
    let src = "if so tru(y)\nshow numb(1)\nend if\n";
    let out = format(src, Style::English).unwrap();
    assert!(out.contains("    show numb(1)"));
}

#[test]
fn symbolic_style() {
    let src = "show numb(2) plus numb(3)\n";
    let out = format(src, Style::Symbolic).unwrap();
    assert!(out.contains("numb(2) + numb(3)"));
}

#[test]
fn symbolic_input_formats_to_english() {
    // desugar + fmt together: `+` is accepted as input, English emitted by default
    let src = "show numb(2) + numb(3)\n";
    // The formatter runs after desugar (because parse() calls lex() which calls desugar)
    let out = format(src, Style::English).unwrap();
    assert!(out.contains("plus"));
}

#[test]
fn symbolic_output_reparses() {
    let src = "show numb(6) minus numb(2)\nshow numb(6) divided by numb(2)\nshow text(a) joined with text(b)\n";
    let sym = format(src, Style::Symbolic).unwrap();
    assert!(hydrav::parser::parse(&sym).is_ok(),
        "symbolic output did not parse:\n{}", sym);
}

#[test]
fn round_trip_tour() {
    if let Ok(src) = std::fs::read_to_string("examples/tour.hv") {
        round_trip(&src);
    }
}
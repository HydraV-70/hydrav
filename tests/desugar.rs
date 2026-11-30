use hydrav::desugar::desugar;

#[test]
fn mixed_expression() {
    let a = desugar("show numb(2) + numb(3) * numb(4) == numb(14)");
    assert!(a.contains("plus"));
    assert!(a.contains("multiply"));
    assert!(a.contains("is equal to"));
}

#[test]
fn does_not_touch_numb_sign() {
    assert_eq!(desugar("numb(-5)"), "numb(-5)");
}

#[test]
fn does_not_touch_text() {
    assert_eq!(desugar("text(a+b)"), "text(a+b)");
}

#[test]
fn preserves_comment_bodies() {
    assert_eq!(desugar("// a + b"), "// a + b");
}
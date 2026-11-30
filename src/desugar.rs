//! Translate symbolic operators to English keywords at the source level.

const ALIASES: &[(&str, &str)] = &[
    ("==", "is equal to"),
    ("!=", "is not equal to"),
    (">=", "is at least"),
    ("<=", "is at most"),
    ("&&", "and also"),
    ("||", "or else"),
    (">",  "is bigger than"),
    ("<",  "is smaller than"),
    ("+",  "plus"),
    ("*",  "multiply"),
    ("%",  "remainder of"),
];

pub fn desugar(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len() + src.len() / 8);
    let mut i = 0usize;
    let mut paren_depth = 0i32;
    let mut in_constructor = false;
    let mut in_line_comment = false;

    while i < bytes.len() {
        let c = bytes[i];

        // Newline resets line-comment state
        if c == b'\n' {
            in_line_comment = false;
            out.push('\n');
            i += 1;
            continue;
        }

        // Inside a line comment: emit verbatim
        if in_line_comment {
            out.push(c as char);
            i += 1;
            continue;
        }

        // Detect start of a line comment
        if c == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            in_line_comment = true;
            out.push('/');
            out.push('/');
            i += 2;
            continue;
        }

        // Inside a constructor: emit verbatim until we close all parens
        if in_constructor {
            if c == b'(' {
                paren_depth += 1;
            } else if c == b')' {
                paren_depth -= 1;
                if paren_depth == 0 {
                    in_constructor = false;
                }
            }
            out.push(c as char);
            i += 1;
            continue;
        }

        // Detect entering a constructor
        if let Some(name_len) = starts_constructor(bytes, i) {
            in_constructor = true;
            paren_depth = 1;
            // Emit the constructor name
            for k in 0..name_len {
                out.push(bytes[i + k] as char);
            }
            i += name_len;
            // Skip whitespace before the opening paren
            while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
                out.push(bytes[i] as char);
                i += 1;
            }
            // Emit the opening paren
            if i < bytes.len() && bytes[i] == b'(' {
                out.push('(');
                i += 1;
            }
            continue;
        }

        // Free code: try alias substitution
        if let Some((sym, word)) = match_alias(bytes, i) {
            // Don't substitute `//` as a comment
            if sym == "/" && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                out.push('/');
                i += 1;
                continue;
            }
            // Add spaces around the substitution
            let needs_pre_space = !out.is_empty()
                && !out.ends_with(' ')
                && !out.ends_with('\n')
                && !out.ends_with('(');
            if needs_pre_space {
                out.push(' ');
            }
            out.push_str(word);
            let next = bytes.get(i + sym.len()).copied().unwrap_or(b'\n');
            if !(next == b' ' || next == b'\t' || next == b'\n' || next == b')') {
                out.push(' ');
            }
            i += sym.len();
            continue;
        }

        // Plain character
        out.push(c as char);
        i += 1;
    }
    out
}

fn starts_constructor(b: &[u8], i: usize) -> Option<usize> {
    const NAMES: &[&str] = &["numb", "text", "script", "let", "list", "map"];
    for name in NAMES {
        let n = name.len();
        if i + n > b.len() {
            continue;
        }
        if &b[i..i + n] == name.as_bytes() {
            // Must not be part of a longer identifier
            let before_ok = i == 0 || !is_ident(b[i - 1]);
            let after_ok = i + n == b.len() || !is_ident(b[i + n]);
            if before_ok && after_ok {
                // Check what follows: optional whitespace then `(`
                let mut j = i + n;
                while j < b.len() && (b[j] == b' ' || b[j] == b'\t') {
                    j += 1;
                }
                if j < b.len() && b[j] == b'(' {
                    return Some(n);
                }
            }
        }
    }
    None
}

fn match_alias(b: &[u8], i: usize) -> Option<(&'static str, &'static str)> {
    for (sym, word) in ALIASES {
        let n = sym.len();
        if i + n > b.len() {
            continue;
        }
        if &b[i..i + n] == sym.as_bytes() {
            return Some((sym, word));
        }
    }
    None
}

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_operators() {
        assert_eq!(desugar("show numb(2) + numb(3)"), "show numb(2) plus numb(3)");
        assert_eq!(desugar("show numb(2)*numb(3)"), "show numb(2) multiply numb(3)");
        assert_eq!(desugar("show numb(10)%numb(3)"), "show numb(10) remainder of numb(3)");
    }

    #[test]
    fn comparisons() {
        assert_eq!(desugar("let(x)==numb(1)"), "let(x) is equal to numb(1)");
        assert_eq!(desugar("let(x)!=numb(1)"), "let(x) is not equal to numb(1)");
        assert_eq!(desugar("let(x)>=numb(1)"), "let(x) is at least numb(1)");
        assert_eq!(desugar("let(x)<=numb(1)"), "let(x) is at most numb(1)");
        assert_eq!(desugar("let(x)>numb(1)"), "let(x) is bigger than numb(1)");
        assert_eq!(desugar("let(x)<numb(1)"), "let(x) is smaller than numb(1)");
    }

    #[test]
    fn logic() {
        assert_eq!(desugar("tru(y)&&fal(n)"), "tru(y) and also fal(n)");
        assert_eq!(desugar("tru(y)||fal(n)"), "tru(y) or else fal(n)");
    }

    #[test]
    fn skipped_inside_constructors() {
        assert_eq!(desugar("numb(-5)"), "numb(-5)");
        assert_eq!(desugar("text(a+b)"), "text(a+b)");
        assert_eq!(desugar("text((a+b))"), "text((a+b))");
    }

    #[test]
    fn skipped_inside_comments() {
        assert_eq!(desugar("// this + that"), "// this + that");
        assert_eq!(
            desugar("show numb(1) // a+b\nshow numb(2)+numb(3)"),
            "show numb(1) // a+b\nshow numb(2) plus numb(3)"
        );
    }

    #[test]
    fn not_mistaken_for_substring() {
        assert_eq!(desugar("let(total) numb(1)"), "let(total) numb(1)");
    }

    #[test]
    fn slash_slash_is_still_comment() {
        assert_eq!(
            desugar("numb(1) // / not an operator"),
            "numb(1) // / not an operator"
        );
    }

    #[test]
    fn idempotent() {
        let a = desugar("show numb(2) + numb(3) * numb(4)");
        assert_eq!(desugar(&a), a);
    }
}
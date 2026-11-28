//! ANSI syntax colouring, driven by the real lexer so it never drifts.
use crate::lexer::{lex, Tok};

const RESET: &str = "\x1b[0m";
fn paint(code: &str, s: &str) -> String { format!("\x1b[{}m{}{}", code, s, RESET) }

fn gap(s: &str) -> String {
    let mut out = String::new();
    for line in s.split_inclusive('\n') {
        match line.find("//") {
            Some(i) => { out.push_str(&line[..i]); out.push_str(&paint("38;5;244", &line[i..])); }
            None => out.push_str(line),
        }
    }
    out
}

fn color(t: &Tok, text: &str) -> String {
    use Tok::*;
    let code = match t {
        Num(_) | BareNum(_) => "38;5;141",
        Text(_) | Script(_) => "38;5;114",
        True | False | Nothing => "38;5;209",
        LetVar(_) => "38;5;117",
        ListStart | MapStart => "38;5;81",
        IfSo | IfNotSo | IfNot | EndIf | Repeat | RepeatWith | EndRepeat | Conloop
        | EndConloop | Make | EndMake | Try | Catch | EndTry | GiveBack | Stop | Skip => "38;5;207",
        Show | Ask | Use | Call | Set | Fail => "38;5;81",
        Plus | Minus | Multiply | Divide | Remainder | Concat | Eq | Ne | Gt | Lt | Ge | Le
        | And | Or | Not | At => "38;5;221",
        With | From | To | Step => "38;5;245",
        Ident(_) => "38;5;223",
        _ => "",
    };
    if code.is_empty() { text.to_string() } else { paint(code, text) }
}

pub fn highlight(src: &str) -> String {
    let toks = match lex(src) { Ok(t) => t, Err(_) => return src.to_string() };
    let mut out = String::new();
    let mut cursor = 0usize;
    for t in &toks {
        if t.span.start > cursor { out.push_str(&gap(&src[cursor..t.span.start])); }
        if t.span.end <= t.span.start { continue; }
        let text = &src[t.span.start..t.span.end];
        if matches!(t.tok, Tok::Newline) { out.push_str(text); } else { out.push_str(&color(&t.tok, text)); }
        cursor = t.span.end;
    }
    if cursor < src.len() { out.push_str(&gap(&src[cursor..])); }
    out
}

/// Turn on VT processing for legacy Windows consoles.
pub fn enable_ansi() {
    #[cfg(windows)]
    unsafe {
        extern "system" {
            fn GetStdHandle(h: u32) -> *mut std::ffi::c_void;
            fn GetConsoleMode(h: *mut std::ffi::c_void, m: *mut u32) -> i32;
            fn SetConsoleMode(h: *mut std::ffi::c_void, m: u32) -> i32;
        }
        let h = GetStdHandle(0xFFFF_FFF6);
        let mut mode = 0u32;
        if GetConsoleMode(h, &mut mode) != 0 { SetConsoleMode(h, mode | 0x0004); }
    }
}
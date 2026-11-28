//! Interactive Hydrav shell: `hydrav repl`
use std::io::{BufRead, Write};

use crate::ast::StmtKind;
use crate::diagnostics;
use crate::interp::Interp;
use crate::lexer::{self, Tok};
use crate::parser;

fn open_blocks(src: &str) -> i32 {
    match lexer::lex(src) {
        Ok(toks) => {
            let mut n = 0;
            for t in toks {
                match t.tok {
                    Tok::IfSo | Tok::Repeat | Tok::RepeatWith | Tok::Conloop | Tok::Make | Tok::Try => n += 1,
                    Tok::EndIf | Tok::EndRepeat | Tok::EndConloop | Tok::EndMake | Tok::EndTry => n -= 1,
                    _ => {}
                }
            }
            n
        }
        Err(_) => 0,
    }
}

pub fn run() -> i32 {
    println!("Hydrav {} - simple English programming", env!("CARGO_PKG_VERSION"));
    println!("type :help for help, :quit to leave");
    let mut it = Interp::new();
    let stdin = std::io::stdin();
    let mut buf = String::new();
    loop {
        let prompt = if buf.is_empty() { "hydrav> " } else { "   ...> " };
        print!("{}", prompt);
        std::io::stdout().flush().ok();
        let mut line = String::new();
        match stdin.lock().read_line(&mut line) { Ok(0) => break, Ok(_) => {} Err(_) => break }
        let trimmed = line.trim();
        if buf.is_empty() && trimmed.starts_with(':') {
            match trimmed {
                ":quit" | ":q" | ":exit" => break,
                ":help" => {
                    println!("let(x) numb(10)   show text(hi)   ask text(name?)");
                    println!("if so ... if not ... end if      repeat numb(3) ... end repeat");
                    println!("conloop ... end conloop          make f with let(a) ... end make");
                    println!("use math   call math.sqrt(numb(16))   :vars   :quit");
                }
                ":vars" => {
                    for (k, v) in it.globals.borrow().vars.iter() {
                        println!("let({}) = {}", k, v.repr());
                    }
                }
                "" => {}
                _ => println!("I do not know that command. Try :help"),
            }
            continue;
        }
        buf.push_str(&line);
        if open_blocks(&buf) > 0 { continue; }
        let src = buf.clone();
        buf.clear();
        if src.trim().is_empty() { continue; }
        match parser::parse(&src) {
            Err(e) => eprint!("{}", diagnostics::render(&e, "<repl>", &src)),
            Ok(prog) => {
                let g = it.globals.clone();
                for s in &prog {
                    if let StmtKind::ExprStmt(e) = &s.kind {
                        match it.eval(e, &g) {
                            Ok(v) => if !matches!(v, crate::value::Value::Nothing) { println!("{}", v.repr()); },
                            Err(e) => { eprint!("{}", diagnostics::render(&e, "<repl>", &src)); break; }
                        }
                        continue;
                    }
                    if let Err(e) = it.block(std::slice::from_ref(s), &g) {
                        eprint!("{}", diagnostics::render(&e, "<repl>", &src));
                        break;
                    }
                }
            }
        }
    }
    println!("goodbye");
    0
}
fn run(src: &str) -> String {
    let (out, res) = hydrav::run_with_io(src, "", vec![]);
    if let Err(e) = res { panic!("error: {}\noutput: {}", e.message, out); }
    out
}

#[test]
fn channel_roundtrip() {
    let src = "use task\nlet(ch) call task.channel()\ncall task.send(let(ch), numb(42))\nshow call task.recv(let(ch))\n";
    assert_eq!(run(src), "42\n");
}

#[test]
fn channel_carries_structures() {
    let src = "use task\nlet(ch) call task.channel()\ncall task.send(let(ch), list(numb(1), numb(2)))\nshow call task.recv(let(ch))\n";
    assert_eq!(run(src), "[1, 2]\n");
}

#[test]
fn closed_channel_returns_nul() {
    let src = "use task\nuse convert\nlet(ch) call task.channel()\ncall task.close(let(ch))\nshow call convert.is_nul(call task.recv(let(ch)))\n";
    assert_eq!(run(src), "tru(y)\n");
}

#[test]
fn try_recv_on_empty() {
    let src = "use task\nuse convert\nlet(ch) call task.channel()\nshow call convert.is_nul(call task.try_recv(let(ch)))\n";
    assert_eq!(run(src), "tru(y)\n");
}

#[test]
fn worker_sends_value() {
    let src = "use task\n\
make tx_worker with let(ch)\n\
    call task.send(let(ch), numb(7))\n\
end make\n\
let(ch) call task.channel()\n\
let(w) call task.spawn(text(tx_worker), list(let(ch)))\n\
show call task.recv(let(ch))\n\
call task.join(let(w))\n";
    assert_eq!(run(src), "7\n");
}

#[test]
fn send_on_closed_errors() {
    let src = "use task\nlet(ch) call task.channel()\ncall task.close(let(ch))\ncall task.send(let(ch), numb(1))\n";
    let (_, res) = hydrav::run_with_io(src, "", vec![]);
    assert!(res.is_err());
    assert!(res.unwrap_err().message.contains("closed"));
}
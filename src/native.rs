//! Compiled-in Rust crates. Each module sits behind a cargo feature, so the
//! default build has zero dependencies. Add your own in six lines.
#![allow(dead_code)]
#![allow(unused_imports)]

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::diagnostics::{Error, Span};
use crate::value::{Arity, Module, Native, Value};

fn native(name: &str, arity: Arity,
          f: impl Fn(&[Value], Span) -> Result<Value, Error> + 'static) -> Value {
    Value::Native(Rc::new(Native { name: name.into(), arity, f: Rc::new(f) }))
}

pub fn names() -> Vec<&'static str> {
    #[allow(unused_mut)]
    let mut v = Vec::new();
    #[cfg(feature = "regex")] { v.push("regex"); }
    #[cfg(feature = "serial")] { v.push("serial"); }
    v
}


pub fn module(name: &str) -> Option<Value> {
    match name {
        #[cfg(feature = "regex")]
        "regex" => Some(regex_module()),
        #[cfg(feature = "serial")]
        "serial" => Some(serial_module()),
        _ => None,
    }
}

// --------------------------- regex -----------------------------------------

#[cfg(feature = "regex")]
fn regex_module() -> Value {
    let mut items = BTreeMap::new();
    items.insert("is_match".to_string(), native("regex.is_match", Arity::Exactly(2), |a, s| {
        let pat = a[0].as_text("regex.is_match", s)?;
        let txt = a[1].as_text("regex.is_match", s)?;
        let re = regex::Regex::new(&pat).map_err(|e| Error::new(format!("bad pattern: {}", e), s))?;
        Ok(Value::Bool(re.is_match(&txt)))
    }));
    items.insert("find".to_string(), native("regex.find", Arity::Exactly(2), |a, s| {
        let pat = a[0].as_text("regex.find", s)?;
        let txt = a[1].as_text("regex.find", s)?;
        let re = regex::Regex::new(&pat).map_err(|e| Error::new(format!("bad pattern: {}", e), s))?;
        Ok(match re.find(&txt) { Some(m) => Value::text(m.as_str()), None => Value::Nothing })
    }));
    items.insert("replace".to_string(), native("regex.replace", Arity::Exactly(3), |a, s| {
        let pat = a[0].as_text("regex.replace", s)?;
        let txt = a[1].as_text("regex.replace", s)?;
        let to = a[2].as_text("regex.replace", s)?;
        let re = regex::Regex::new(&pat).map_err(|e| Error::new(format!("bad pattern: {}", e), s))?;
        Ok(Value::text(re.replace_all(&txt, to.as_str()).to_string()))
    }));
    items.insert("split".to_string(), native("regex.split", Arity::Exactly(2), |a, s| {
        let pat = a[0].as_text("regex.split", s)?;
        let txt = a[1].as_text("regex.split", s)?;
        let re = regex::Regex::new(&pat).map_err(|e| Error::new(format!("bad pattern: {}", e), s))?;
        Ok(Value::list(re.split(&txt).map(Value::text).collect()))
    }));
    Value::Module(Rc::new(Module { name: "regex".into(), items }))
}

// --------------------------- serial (robotics) ------------------------------

#[cfg(feature = "serial")]
thread_local! {
    static PORTS: std::cell::RefCell<BTreeMap<String, std::cell::RefCell<Box<dyn serialport::SerialPort>>>>
        = std::cell::RefCell::new(BTreeMap::new());
}

#[cfg(feature = "serial")]
fn serial_module() -> Value {
    use std::io::{Read, Write};
    let mut items = BTreeMap::new();

    items.insert("ports".to_string(), native("serial.ports", Arity::Exactly(0), |_a, s| {
        let list = serialport::available_ports()
            .map_err(|e| Error::new(format!("I could not list ports: {}", e), s))?;
        Ok(Value::list(list.into_iter().map(|p| Value::text(p.port_name)).collect()))
    }));
    items.insert("open".to_string(), native("serial.open", Arity::Exactly(3), |a, s| {
        let id = a[0].as_text("serial.open", s)?;
        let path = a[1].as_text("serial.open", s)?;
        let baud = a[2].as_num("serial.open", s)? as u32;
        let port = serialport::new(path.as_str(), baud)
            .timeout(std::time::Duration::from_millis(200))
            .open()
            .map_err(|e| Error::new(format!("I could not open {}: {}", path, e), s))?;
        PORTS.with(|m| m.borrow_mut().insert(id, std::cell::RefCell::new(port)));
        Ok(Value::Bool(true))
    }));
    items.insert("write".to_string(), native("serial.write", Arity::Exactly(2), |a, s| {
        let id = a[0].as_text("serial.write", s)?;
        let data = a[1].as_text("serial.write", s)?;
        PORTS.with(|m| {
            let m = m.borrow();
            let p = m.get(&id).ok_or_else(|| Error::new(format!("no open port named {}", id), s))?;
            let n = p.borrow_mut().write(data.as_bytes())
                .map_err(|e| Error::new(format!("write failed: {}", e), s))?;
            Ok(Value::Num(n as f64))
        })
    }));
    items.insert("read".to_string(), native("serial.read", Arity::Exactly(2), |a, s| {
        let id = a[0].as_text("serial.read", s)?;
        let want = (a[1].as_num("serial.read", s)? as usize).min(65536);
        PORTS.with(|m| {
            let m = m.borrow();
            let p = m.get(&id).ok_or_else(|| Error::new(format!("no open port named {}", id), s))?;
            let mut buf = vec![0u8; want];
            match p.borrow_mut().read(&mut buf) {
                Ok(n) => Ok(Value::text(String::from_utf8_lossy(&buf[..n]).to_string())),
                Err(e) if e.kind() == std::io::ErrorKind::TimedOut => Ok(Value::text("")),
                Err(e) => Err(Error::new(format!("read failed: {}", e), s)),
            }
        })
    }));
    items.insert("close".to_string(), native("serial.close", Arity::Exactly(1), |a, s| {
        let id = a[0].as_text("serial.close", s)?;
        Ok(Value::Bool(PORTS.with(|m| m.borrow_mut().remove(&id).is_some())))
    }));

    Value::Module(Rc::new(Module { name: "serial".into(), items }))
}
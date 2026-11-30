//! The Hydrav interpreter compiled to WebAssembly.
//! Exposes run / check / format to JavaScript.
use wasm_bindgen::prelude::*;

/// Run a Hydrav program and return everything it printed.
#[wasm_bindgen]
pub fn run_hydrav(src: &str) -> String {
    let (out, res) = hydrav::run_with_io(src, "", Vec::new());
    match res {
        Ok(()) => out,
        Err(e) => format!("{}hydrav error: {}\n", out, e.message),
    }
}

/// Static check only. Empty string means no mistakes.
#[wasm_bindgen]
pub fn check_hydrav(src: &str) -> String {
    match hydrav::check_source(src) {
        Ok(()) => String::new(),
        Err(e) => e.message,
    }
}

/// Format Hydrav source. Returns the input unchanged if it cannot be parsed.
#[wasm_bindgen]
pub fn format_hydrav(src: &str) -> String {
    hydrav::formatter::format(src, hydrav::formatter::Style::English)
        .unwrap_or_else(|_| src.to_string())
}

/// The Hydrav version baked into this build.
#[wasm_bindgen]
pub fn hydrav_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

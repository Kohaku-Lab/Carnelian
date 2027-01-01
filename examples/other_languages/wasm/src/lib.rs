//! Browser and Node.js WebAssembly entry point.

use wasm_bindgen::prelude::*;

/// Return a receipt or throw a JavaScript Error.
#[wasm_bindgen]
pub fn receipt(text: &str) -> Result<String, JsError> {
    shop::receipt(text).map_err(|error| JsError::new(&error.to_string()))
}

//! Native Node.js entry point.

/// Return a receipt or throw a JavaScript Error.
#[napi_derive::napi]
pub fn receipt(text: String) -> napi::Result<String> {
    shop::receipt(&text).map_err(|error| napi::Error::from_reason(error.to_string()))
}

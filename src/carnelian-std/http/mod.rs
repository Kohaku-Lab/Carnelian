//! Synchronous HTTP requests and streaming downloads.

mod client;
mod files;

pub use client::{fetch, Error, Response};
pub use files::{download, DownloadError};

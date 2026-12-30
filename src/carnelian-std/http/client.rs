//! A shared connection pool for HTTP requests with system certificate verification.

use std::io::{self, Read};
use std::sync::LazyLock;
use std::time::Duration;

use ureq::config::RedirectAuthHeaders;
use ureq::http::{Request, Uri};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, Body, RequestExt, ResponseExt};

use crate::Dict;

static CLIENT: LazyLock<Agent> = LazyLock::new(|| {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    Agent::config_builder()
        .tls_config(tls)
        .http_status_as_error(false)
        .redirect_auth_headers(RedirectAuthHeaders::SameHost)
        .build()
        .new_agent()
});

/// A response and its source without credentials or a query string.
pub struct Response {
    pub status: i64,
    pub body: Vec<u8>,
    pub headers: Dict<String, String>,
    pub source: String,
}

/// A failed request, with the status if a response arrived.
#[derive(Debug)]
pub struct Error {
    pub message: String,
    pub status: Option<i64>,
    pub timed_out: bool,
}

impl Error {
    /// An invalid request without any server response.
    fn invalid(message: &str) -> Self {
        Self { message: message.to_owned(), status: None, timed_out: false }
    }

    /// A network failure while sending a request or reading the response.
    fn network(source: &str, status: Option<i64>, error: ureq::Error) -> Self {
        let timed_out = match &error {
            ureq::Error::Timeout(_) => true,
            ureq::Error::Io(e) => e.kind() == io::ErrorKind::TimedOut,
            _ => false,
        };
        let reason = match error {
            _ if timed_out => "request timed out".to_owned(),
            ureq::Error::BadUri(_) => "invalid URL".to_owned(),
            ureq::Error::Protocol(_) => "invalid HTTP response".to_owned(),
            _ => error.to_string(),
        };
        Self { message: format!("{source}: {reason}"), status, timed_out }
    }
}

/// The status, source and unread response body.
pub(super) struct Reply {
    pub status: i64,
    source: String,
    pub raw: ureq::http::Response<Body>,
}

impl Reply {
    /// Locates a network read failure after receiving the response headers.
    pub fn failed(&self, error: io::Error) -> Error {
        Error::network(&self.source, Some(self.status), error.into())
    }
}

/// The public part of a URL for error reporting.
fn source(uri: &Uri) -> String {
    let host = uri.authority().unwrap().as_str().rsplit('@').next().unwrap();
    format!("{}://{host}{}", uri.scheme_str().unwrap(), uri.path())
}

/// The number of seconds allowed for a request or for each wait during a download.
pub(super) enum Timeout {
    Total(f64),
    PerRead(f64),
}

/// Sends a request, following GET redirects before checking the final status.
pub(super) fn request(
    url: &str,
    headers: Option<&Dict<String, String>>,
    timeout: Timeout,
    check: bool,
    json: Option<&str>,
) -> Result<Reply, Error> {
    let (Timeout::Total(seconds) | Timeout::PerRead(seconds)) = timeout;
    let limit = Duration::try_from_secs_f64(seconds)
        .map_err(|_| Error::invalid("timeout must be a non-negative number of seconds"))?;

    let uri: Uri = url.parse().map_err(|_| Error::invalid("invalid URL"))?;
    if !matches!(uri.scheme_str(), Some("http" | "https")) || uri.host().is_none() {
        return Err(Error::invalid("expected an http:// or https:// URL"));
    }
    let origin = source(&uri);
    let mut builder = Request::builder().uri(uri);

    if let Some(headers) = headers {
        for (name, value) in headers {
            if json.is_none() || !name.eq_ignore_ascii_case("content-type") {
                builder = builder.header(name, value);
            }
        }
    }
    if json.is_some() {
        builder = builder.method("POST").header("Content-Type", "application/json");
    }

    let request = builder
        .body(json.unwrap_or_default().as_bytes())
        .map_err(|_| Error::invalid("invalid HTTP header"))?;

    let config = request
        .with_agent(&*CLIENT)
        .configure()
        .max_redirects(if json.is_some() { 0 } else { 10 })
        .max_redirects_will_error(false);
    let config = match timeout {
        Timeout::Total(_) => config.timeout_global(Some(limit)),
        Timeout::PerRead(_) => config
            .timeout_resolve(Some(limit))
            .timeout_connect(Some(limit))
            .timeout_per_read(Some(limit)),
    };
    let raw = config.run().map_err(|e| Error::network(&origin, None, e))?;

    let source = source(raw.get_uri());
    let status = i64::from(raw.status().as_u16());
    if check && !raw.status().is_success() {
        let message = format!("{source}: HTTP {}", raw.status());
        return Err(Error { message, status: Some(status), timed_out: false });
    }
    Ok(Reply { source, status, raw })
}

/// Reads a complete response into memory.
pub fn fetch(
    url: &str,
    headers: Option<&Dict<String, String>>,
    timeout: f64,
    check: bool,
    json: Option<&str>,
) -> Result<Response, Error> {
    let mut reply = request(url, headers, Timeout::Total(timeout), check, json)?;
    let mut body = Vec::new();
    let read = reply.raw.body_mut().as_reader().read_to_end(&mut body);
    read.map_err(|e| reply.failed(e))?;

    let headers = reply
        .raw
        .headers()
        .iter()
        .map(|(key, value)| {
            (key.as_str().to_owned(), String::from_utf8_lossy(value.as_bytes()).into_owned())
        })
        .collect();
    Ok(Response { status: reply.status, body, headers, source: reply.source })
}

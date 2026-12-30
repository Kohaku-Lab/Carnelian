//! The loopback socket and one HTTP exchange.

use std::io::{self, Read};
use tiny_http::{Header, Response, Server};

/// A local HTTP server.
pub struct Listener(Server);

/// Opens an unused loopback port and announces its address.
pub fn listen() -> io::Result<Listener> {
    let server = Server::http("127.0.0.1:0").map_err(io::Error::other)?;
    println!("{}", server.server_addr());
    Ok(Listener(server))
}

impl Listener {
    /// Reads one request, calls the application and sends its JSON response.
    pub fn once(&self, route: impl Fn(&str, &str, &[u8]) -> (i64, String)) -> io::Result<()> {
        let mut request = self.0.recv()?;
        let mut data = Vec::new();
        request.as_reader().take(65537).read_to_end(&mut data)?;
        let (status, text) = route(request.method().as_str(), request.url(), &data);

        let json = Header::from_bytes("Content-Type", "application/json").unwrap();
        let response =
            Response::from_string(text).with_header(json).with_status_code(status as u16);
        request.respond(response)
    }
}

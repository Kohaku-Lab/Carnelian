//! The server: takes what the editor says, and tells it what is wrong when nothing more comes.

use std::io::{self, BufReader, Read, Write};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use crate::imports::Json;
use crate::serve::documents::Documents;
use crate::serve::messages::{answer, failure, notice, object, read, text, unknown, write};

/// How long nobody has to write until the files are checked.
const PAUSE: Duration = Duration::from_millis(150);

/// Serves one editor until it says `exit` or goes away. Gives whether it said `shutdown` before.
pub fn serve(from: impl Read + Send + 'static, to: &mut impl Write) -> io::Result<bool> {
    let (send, messages) = channel();
    thread::spawn(move || {
        let mut from = BufReader::new(from);
        while let Ok(Some(message)) = read(&mut from) {
            if send.send(message).is_err() {
                return;
            }
        }
    });

    let mut server = Server { to, documents: Documents::default(), is_new: false, is_over: false };
    server.run(&messages)?;
    Ok(server.is_over)
}

/// What the server knows.
struct Server<'a, W: Write> {
    to: &'a mut W,
    documents: Documents,
    /// Whether something changed since the files were checked.
    is_new: bool,
    /// Whether the editor said `shutdown`.
    is_over: bool,
}

impl<W: Write> Server<'_, W> {
    /// Takes one message after the other.
    fn run(&mut self, messages: &Receiver<Json>) -> io::Result<()> {
        loop {
            let next = match self.is_new {
                true => messages.recv_timeout(PAUSE),
                false => messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };

            match next {
                Ok(message) if message.get("method").text() == "exit" => return Ok(()),
                Ok(message) => self.take(&message)?,
                Err(RecvTimeoutError::Timeout) => self.check()?,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        }
    }

    /// Does what a message says.
    fn take(&mut self, message: &Json) -> io::Result<()> {
        let (method, id) = (message.get("method").text(), message.get("id"));
        let params = message.get("params");
        let document = params.get("textDocument");
        let address = document.get("uri").text();

        if *id != Json::Null && !method.is_empty() {
            return self.request(method, id, address, params);
        }
        match method {
            "textDocument/didOpen" => self.documents.put(address, document.get("text").text()),
            "textDocument/didChange" => {
                // The whole text comes each time.
                if let Some(change) = params.get("contentChanges").items().last() {
                    self.documents.put(address, change.get("text").text());
                }
            }

            "textDocument/didClose" => {
                self.documents.close(address);
                self.tell(address, Vec::new())?;
            }
            "textDocument/didSave" => self.documents.saved(),
            _ => return Ok(()),
        }
        self.is_new = true;
        Ok(())
    }

    /// Answer a request without scheduling another diagnostic pass.
    fn request(&mut self, method: &str, id: &Json, address: &str, params: &Json) -> io::Result<()> {
        let result = match method {
            "initialize" => {
                self.documents.initialize(params);
                abilities()
            }
            "shutdown" => {
                self.is_over = true;
                Json::Null
            }

            "textDocument/hover"
            | "textDocument/definition"
            | "textDocument/documentSymbol"
            | "textDocument/references"
            | "textDocument/documentHighlight"
            | "textDocument/codeAction"
            | "textDocument/completion"
            | "textDocument/signatureHelp" => self.documents.query(method, address, params),

            "textDocument/prepareRename" | "textDocument/rename" => {
                let prepare = method == "textDocument/prepareRename";
                match self.documents.rename(address, params, prepare) {
                    Ok(result) => result,
                    Err(reason) => return write(self.to, &failure(id, -32803, reason)),
                }
            }

            "carnelian/stdlib" => {
                let source = crate::stdlib::source(params.get("module").text());
                source.map_or(Json::Null, |file| text(file.text))
            }

            "textDocument/formatting" => {
                let made = self.documents.laid_out(address);
                made.map_or(Json::Null, |(text, made)| Json::List(edits(text, &made)))
            }
            _ => return write(self.to, &unknown(id, method)),
        };
        write(self.to, &answer(id, result))
    }

    /// Checks every open file, since one can be about another.
    fn check(&mut self) -> io::Result<()> {
        self.is_new = false;
        for address in self.documents.addresses() {
            if let Some(found) = self.documents.check(&address) {
                self.tell(&address, found)?;
            }
        }
        Ok(())
    }

    /// Tells the editor everything that is wrong with a file.
    fn tell(&mut self, address: &str, found: Vec<Json>) -> io::Result<()> {
        let params = object([("uri", text(address)), ("diagnostics", Json::List(found))]);
        write(self.to, &notice("textDocument/publishDiagnostics", params))
    }
}

/// What an editor does to a text so that it becomes another one: nothing, or all of it anew.
fn edits(old: &str, new: &str) -> Vec<Json> {
    if old == new {
        return Vec::new();
    }
    let at = |line: usize| {
        object([("line", Json::Number(line as f64)), ("character", Json::Number(0.0))])
    };
    let all = object([("start", at(0)), ("end", at(old.split('\n').count()))]);
    vec![object([("range", all), ("newText", text(new))])]
}

/// What this server can do.
fn abilities() -> Json {
    // Files are told of when they are opened and closed, and come as a whole when they change.
    let files = object([
        ("openClose", Json::Bool(true)),
        ("change", Json::Number(1.0)),
        ("save", Json::Bool(true)),
    ]);

    let triggers = |chars: &[&str]| {
        let keys = chars.iter().map(|c| text(*c)).collect();
        object([("triggerCharacters", Json::List(keys))])
    };

    let navigation = [
        ("referencesProvider", Json::Bool(true)),
        ("documentHighlightProvider", Json::Bool(true)),
        ("renameProvider", object([("prepareProvider", Json::Bool(true))])),
    ];

    let tools = [
        ("textDocumentSync", files),
        ("positionEncoding", text("utf-16")),
        ("documentFormattingProvider", Json::Bool(true)),
        ("hoverProvider", Json::Bool(true)),
        ("codeActionProvider", Json::Bool(true)),
        ("definitionProvider", Json::Bool(true)),
        ("documentSymbolProvider", Json::Bool(true)),
        ("completionProvider", triggers(&["."])),
        ("signatureHelpProvider", triggers(&["(", ",", "="])),
    ];

    let all = object(tools.into_iter().chain(navigation));
    let who = object([("name", text("carnelian")), ("version", text(crate::VERSION))]);
    object([("capabilities", all), ("serverInfo", who)])
}

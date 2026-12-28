mod settings;

use settings::{load, load_or_stop, parse, save, server, Server};
use std::error::Error;

/// Says why a text gives no server.
fn try_text(text: &str) -> Result<Server, Box<dyn Error>> {
    Ok(server(&parse(text)?)?)
}

fn main() {
    let file = std::env::temp_dir().join(format!("carnelian-{}.conf", std::process::id()));
    let path = file.to_str().unwrap();
    save(path, &Server::new("localhost".to_owned(), 8080, 2, true)).unwrap();
    println!("{:?}", load_or_stop(path));
    std::fs::remove_file(path).unwrap();

    let error = load("missing.conf").unwrap_err();
    println!("{error}, because of an error below it: {}", error.source().is_some());

    println!("{:?}", try_text("host = example.org\n\n# the usual one\nport = 443").unwrap());
    for text in ["port = 80", "host = a\nport = many", "host = a\nport = 70000", "host: a"] {
        println!("{}", try_text(text).unwrap_err());
    }
}

//! Echo two simultaneous clients until both have closed their write halves.

use std::io::Result;
use std::net::SocketAddr;

use bytes::BytesMut;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// Echo exactly the bytes received, including partial reads.
async fn echo(mut stream: TcpStream) -> Result<()> {
    let mut buffer = BytesMut::zeroed(4);
    loop {
        let count = stream.read(&mut buffer).await?;
        if count == 0 {
            return Ok(());
        }
        stream.write_all(&buffer[..count]).await?;
    }
}

/// Accept both clients before starting either reply.
async fn serve(listener: TcpListener) -> Result<()> {
    let (first, _) = listener.accept().await?;
    let (second, _) = listener.accept().await?;
    tokio::try_join!(echo(first), echo(second))?;
    Ok(())
}

/// Send one line, close the write half and check the complete reply.
async fn client(address: SocketAddr, message: &str) -> Result<String> {
    let mut socket = TcpStream::connect(address).await?;
    let sent = format!("{message}\n").into_bytes();
    socket.write_all(&sent).await?;
    socket.shutdown().await?;

    let mut reply = BytesMut::with_capacity(sent.len() + 1);
    while socket.read_buf(&mut reply).await? != 0 {
        assert!(reply.len() <= sent.len());
    }
    assert_eq!(reply.freeze(), sent);
    Ok(message.to_owned())
}

/// Run a local server with two different multi-chunk requests.
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let ((), first, second) = tokio::try_join!(
        serve(listener),
        client(address, "green tea"),
        client(address, "café noir"),
    )?;
    println!("{first}");
    println!("{second}");
    Ok(())
}

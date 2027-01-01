//! The generated exchange must satisfy the Rust upgrade callback's Send requirement.

mod made;

use axum::extract::ws::WebSocketUpgrade;
use axum::extract::State;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use tokio::sync::broadcast;

/// Move the socket and sender into an independent async function.
async fn join(ws: WebSocketUpgrade, State(room): State<broadcast::Sender<String>>) -> Response {
    ws.on_upgrade(move |socket| made::exchange(socket, room))
}

/// Run the broadcast checks and register the generated exchange.
#[tokio::main(flavor = "current_thread")]
async fn main() {
    made::room_ready().await;
    let (room, _) = broadcast::channel(32);
    let _app: Router = Router::new().route("/chat", get(join)).with_state(room);
}

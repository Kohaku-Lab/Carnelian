//! Issue numbered tickets and report how many customers have checked in.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use axum::extract::State;
use axum::routing::{get, post};
use axum::{serve, Json, Router};
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;

/// A customer joining the queue.
#[derive(Deserialize)]
struct Customer {
    name: String,
}

/// A customer's place in line.
#[derive(Serialize)]
struct Ticket {
    name: String,
    number: i64,
}

/// Give the next ticket to the customer in the request.
async fn issue(State(counter): State<Arc<AtomicI64>>, Json(body): Json<Customer>) -> Json<Ticket> {
    let number = counter.fetch_add(1, Ordering::Relaxed) + 1;
    Json(Ticket { name: body.name, number })
}

/// The number of tickets issued so far.
async fn issued(State(counter): State<Arc<AtomicI64>>) -> Json<i64> {
    Json(counter.load(Ordering::Relaxed))
}

/// Serve both routes on the same local address.
#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let counter = Arc::new(AtomicI64::new(0));
    let tickets: Router<Arc<AtomicI64>> = Router::new();
    let routes = tickets.route("/tickets", post(issue)).route("/issued", get(issued));
    let app: Router = routes.with_state(counter);

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    println!("{}", listener.local_addr()?);
    serve(listener, app).await
}

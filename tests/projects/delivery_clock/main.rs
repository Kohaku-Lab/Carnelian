//! Serve delivery estimates from a shop's TOML settings.

use axum::{
    extract::{Query, State},
    routing::get,
    Router,
};
use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use tokio::net::TcpListener;

/// Shop settings shared between requests.
#[derive(Clone, Deserialize)]
struct Settings {
    address: String,
    name: String,
    minutes: i64,
}

/// An order time with its UTC offset.
#[derive(Deserialize)]
struct Order {
    at: String,
}

/// Return the estimated delivery time in UTC.
async fn estimate(State(shop): State<Settings>, Query(order): Query<Order>) -> String {
    let Ok(start) = DateTime::parse_from_rfc3339(&order.at) else {
        return "invalid order time".into();
    };
    let due = start.with_timezone(&Utc) + Duration::minutes(shop.minutes);
    let text = due.format("%Y-%m-%d %H:%M UTC").to_string();
    log::info!("{} due {text}", shop.name);
    text
}

/// Read the configuration and listen on its address.
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let path = std::env::args().nth(1).expect("expected config file");
    let shop: Settings = toml::from_str(&std::fs::read_to_string(path)?)?;
    let listener = TcpListener::bind(&shop.address).await?;
    let app = Router::new().route("/estimate", get(estimate)).with_state(shop);
    println!("{}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}

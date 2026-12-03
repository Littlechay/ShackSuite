//! Shack Server library.
//!
//! The router is built in [`api`], separately from `main`, so it can be tested without binding
//! a socket.

pub mod api;
pub mod db;
pub mod store;

pub use api::{ApiDoc, app};

use sqlx::SqlitePool;

/// State shared by all request handlers.
#[derive(Clone)]
pub struct AppState {
    /// Connection pool for the server's database.
    pub db: SqlitePool,
}

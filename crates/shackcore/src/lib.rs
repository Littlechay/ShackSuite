//! Shared types and logic for Shack Suite.
//!
//! `shackcore` is used by the Shack Server and by the native (Rust) side of each client.
//! The server's OpenAPI description is generated from the types defined here, which keeps
//! the generated TypeScript client in step with the server (see the project specification,
//! Section 3.3).

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub mod adif;
pub mod aurora;
pub mod awards;
pub mod clublog;
pub mod cluster;
pub mod drap;
pub mod dxcc;
pub mod dxped;
pub mod eqsl;
pub mod equipment;
pub mod geo;
pub mod history;
pub mod ionosonde;
pub mod ionosphere;
pub mod iota;
pub mod lotw;
pub mod merge;
pub mod progress;
pub mod propagation;
pub mod pskreporter;
pub mod qrz;
pub mod qso;
pub mod rig;
pub mod rigcaps;
pub mod solar;
pub mod spot;
pub mod station;
pub mod telnet;
pub mod validate;
pub mod wsjtx;

/// URL prefix under which the versioned API is served.
pub const API_PREFIX: &str = "/api/v1";

/// Version of the API served under [`API_PREFIX`].
pub const API_VERSION: &str = "v1";

/// Default TCP port the Shack Server listens on (localhost only in Phase 1).
///
/// This is a placeholder until a port is formally chosen.
pub const DEFAULT_SERVER_PORT: u16 = 8731;

/// Response body of the server health endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct HealthResponse {
    /// Always `"ok"` when the server is up.
    pub status: String,
    /// Version of the running server binary.
    pub server_version: String,
    /// API version the server speaks.
    pub api_version: String,
}

impl HealthResponse {
    /// Builds the response for a healthy server running the given version.
    pub fn ok(server_version: impl Into<String>) -> Self {
        Self {
            status: "ok".to_owned(),
            server_version: server_version.into(),
            api_version: API_VERSION.to_owned(),
        }
    }
}

/// Body of every error response from the API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ErrorResponse {
    /// Human-readable description of what went wrong.
    pub error: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_response_reports_ok_and_api_version() {
        let health = HealthResponse::ok("1.2.3");
        assert_eq!(health.status, "ok");
        assert_eq!(health.server_version, "1.2.3");
        assert_eq!(health.api_version, API_VERSION);
    }

    #[test]
    fn health_response_round_trips_through_json() {
        let health = HealthResponse::ok("1.2.3");
        let json = serde_json::to_string(&health).unwrap();
        let parsed: HealthResponse = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, health);
    }

    #[test]
    fn api_prefix_matches_api_version() {
        assert_eq!(API_PREFIX, format!("/api/{API_VERSION}"));
    }
}

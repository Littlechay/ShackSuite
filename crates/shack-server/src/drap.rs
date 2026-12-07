//! NOAA SWPC's D-region absorption map (`shackcore::drap` reads it), fetched every five
//! minutes once a client first asks for it, and pushed as the `drap` event when it changes.
//! `SHACK_SWPC_URL` points the server at a stand-in for testing, as for the sun indices.

use std::sync::Arc;
use std::time::Duration;

use shackcore::drap::{DrapMap, parse_drap};

use crate::events::ServerEvent;
use crate::feed::{Feed, FeedData, Source};

pub type Drap = Feed<DrapMap>;

impl FeedData for DrapMap {
    fn parse(text: &str) -> Result<Self, String> {
        parse_drap(text)
    }
    fn set_fetched_at(&mut self, at: Option<String>) {
        self.fetched_at = at;
    }
    fn set_error(&mut self, error: Option<String>) {
        self.error = error;
    }
    fn event(data: Arc<Self>) -> ServerEvent {
        ServerEvent::Drap(data)
    }
}

/// SWPC updates the map every minute; a fade-out lasts tens of minutes, so every five is
/// enough to show one coming and going.
pub fn source() -> Source {
    Source {
        env: "SHACK_SWPC_URL",
        base: "https://services.swpc.noaa.gov",
        path: "/text/drap_global_frequencies.txt",
        every: Duration::from_secs(5 * 60),
        retry: Duration::from_secs(2 * 60),
    }
}

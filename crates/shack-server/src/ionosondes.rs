//! The latest ionosonde readings (`shackcore::ionosonde` reads them), fetched every ten
//! minutes once a client or the propagation forecast first asks for them, and pushed as the
//! `ionosondes` event when they change. They come from KC2G's propagation site, which
//! gathers them from the GIRO network; `SHACK_IONOSONDE_URL` points the server elsewhere
//! (a stand-in for testing, or another source with the same format).

use std::sync::Arc;
use std::time::Duration;

use shackcore::ionosonde::{IonosondeSet, parse_stations};

use crate::events::ServerEvent;
use crate::feed::{Feed, FeedData, Source};

pub type Ionosondes = Feed<IonosondeSet>;

impl FeedData for IonosondeSet {
    fn parse(text: &str) -> Result<Self, String> {
        Ok(Self {
            stations: parse_stations(text)?,
            ..Self::default()
        })
    }
    fn set_fetched_at(&mut self, at: Option<String>) {
        self.fetched_at = at;
    }
    fn set_error(&mut self, error: Option<String>) {
        self.error = error;
    }
    fn event(data: Arc<Self>) -> ServerEvent {
        ServerEvent::Ionosondes(data)
    }
}

/// Most stations sound every 5 to 15 minutes; every ten is a fair share of a volunteer's
/// server.
pub fn source() -> Source {
    Source {
        env: "SHACK_IONOSONDE_URL",
        base: "https://prop.kc2g.com",
        path: "/api/stations.json",
        every: Duration::from_secs(10 * 60),
        retry: Duration::from_secs(3 * 60),
    }
}

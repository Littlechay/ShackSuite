//! The IOTA directory and the IOTA finder.
//!
//! The directory (IOTA groups with their boxes, and the DXCC entities that are one group) is
//! downloaded from the IOTA programme's website on request, or loaded from files the user
//! downloaded, and kept in `iota_groups` and `iota_one_dxcc` (migration 0019). The finder
//! looks at every QSO with no IOTA reference that the user hasn't dismissed, and suggests
//! groups from the evidence `shackcore::iota` weighs: one-IOTA countries, QRZ.com's IOTA field
//! from saved lookups, and the grid. Nothing changes until the user applies a suggestion.

use std::collections::HashMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use shackcore::iota::{
    self, Directory, IotaGroup, IotaStatus, IotaSuggestion, QsoFacts, valid_refno,
};
use sqlx::{Row, SqlitePool};
use utoipa::ToSchema;

use crate::events::{EventBus, ServerEvent};

/// Where the IOTA programme publishes its directory. Tests point it at a stand-in.
#[derive(Debug, Clone)]
pub struct IotaUrls {
    pub groups: String,
    pub one_iota: String,
}

impl Default for IotaUrls {
    fn default() -> Self {
        let file = |name: &str| {
            format!(
                "https://www.iota-world.org/islands-on-the-air/downloads/download-file.html?path={name}"
            )
        };
        Self {
            groups: file("groups.json"),
            one_iota: file("dxcc_matches_one_iota.json"),
        }
    }
}

/// The directory files' text, from files the user downloaded.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct IotaFiles {
    /// The text of `groups.json`.
    pub groups: String,
    /// The text of `dxcc_matches_one_iota.json`.
    pub one_iota: String,
}

/// QSOs to give an IOTA reference.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct IotaApply {
    pub items: Vec<IotaApplyItem>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct IotaApplyItem {
    pub qso_id: i64,
    pub refno: String,
}

/// QSOs the finder should leave out (or, with `undo`, consider again).
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct IotaDismiss {
    pub qso_ids: Vec<i64>,
    #[serde(default)]
    pub undo: bool,
}

/// How many QSOs changed.
#[derive(Debug, Clone, Default, Serialize, ToSchema)]
pub struct IotaChanged {
    pub changed: u64,
}

/// Handle to the IOTA directory.
#[derive(Clone)]
pub struct Iota {
    db: SqlitePool,
    http: reqwest::Client,
    urls: IotaUrls,
    events: EventBus,
}

impl Iota {
    pub fn new(db: SqlitePool, urls: IotaUrls, events: EventBus) -> Self {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder()
            .user_agent(concat!("ShackSuite/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(120))
            .build()
            .expect("the HTTP client builds");
        Self {
            db,
            http,
            urls,
            events,
        }
    }

    pub async fn status(&self) -> Result<IotaStatus, sqlx::Error> {
        let row = sqlx::query(
            "SELECT (SELECT COUNT(*) FROM iota_groups) AS groups, \
                    (SELECT COUNT(*) FROM iota_one_dxcc) AS one, \
                    (SELECT updated_at FROM iota_meta WHERE id = 1) AS updated_at, \
                    (SELECT COUNT(*) FROM qsos WHERE COALESCE(iota, '') <> '') AS with_iota, \
                    (SELECT COUNT(*) FROM iota_dismissed) AS dismissed",
        )
        .fetch_one(&self.db)
        .await?;
        Ok(IotaStatus {
            groups: row.try_get("groups")?,
            one_iota_countries: row.try_get("one")?,
            updated_at: row.try_get("updated_at")?,
            qsos_with_iota: row.try_get("with_iota")?,
            dismissed: row.try_get("dismissed")?,
        })
    }

    /// Downloads the directory from the IOTA programme's website.
    pub async fn update(&self) -> Result<IotaStatus, String> {
        let get = |url: String| async move {
            let response = self.http.get(&url).send().await.map_err(|e| {
                format!("the IOTA website couldn't be reached: {}", e.without_url())
            })?;
            if !response.status().is_success() {
                return Err(format!(
                    "the IOTA website answered HTTP {}",
                    response.status().as_u16()
                ));
            }
            response
                .text()
                .await
                .map_err(|e| format!("the IOTA website's answer couldn't be read: {e}"))
        };
        let groups = get(self.urls.groups.clone()).await?;
        let one_iota = get(self.urls.one_iota.clone()).await?;
        self.load(IotaFiles { groups, one_iota }).await
    }

    /// Replaces the directory with the given files' contents.
    pub async fn load(&self, files: IotaFiles) -> Result<IotaStatus, String> {
        let groups = iota::parse_groups(&files.groups)?;
        let one = iota::parse_one_iota(&files.one_iota)?;
        self.store(&groups, &one).await.map_err(|e| e.to_string())?;
        self.status().await.map_err(|e| e.to_string())
    }

    async fn store(&self, groups: &[IotaGroup], one: &[(i64, String)]) -> Result<(), sqlx::Error> {
        let mut tx = self.db.begin().await?;
        sqlx::query("DELETE FROM iota_groups")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM iota_one_dxcc")
            .execute(&mut *tx)
            .await?;
        for g in groups {
            sqlx::query(
                "INSERT OR REPLACE INTO iota_groups \
                 (refno, name, dxcc, lat_a, lat_b, lon_a, lon_b, whitelist, comment) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&g.refno)
            .bind(&g.name)
            .bind(
                g.dxcc
                    .iter()
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join(","),
            )
            .bind(g.lat.0)
            .bind(g.lat.1)
            .bind(g.lon.0)
            .bind(g.lon.1)
            .bind(i64::from(g.whitelist))
            .bind(&g.comment)
            .execute(&mut *tx)
            .await?;
        }
        for (dxcc, refno) in one {
            sqlx::query("INSERT OR REPLACE INTO iota_one_dxcc (dxcc, refno) VALUES (?, ?)")
                .bind(dxcc)
                .bind(refno)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query(
            "UPDATE iota_meta SET updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = 1",
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await
    }

    async fn directory(&self) -> Result<Directory, sqlx::Error> {
        let groups = sqlx::query("SELECT * FROM iota_groups")
            .fetch_all(&self.db)
            .await?
            .iter()
            .map(|r| {
                Ok(IotaGroup {
                    refno: r.try_get("refno")?,
                    name: r.try_get("name")?,
                    dxcc: r
                        .try_get::<String, _>("dxcc")?
                        .split(',')
                        .filter_map(|d| d.trim().parse().ok())
                        .collect(),
                    lat: (r.try_get("lat_a")?, r.try_get("lat_b")?),
                    lon: (r.try_get("lon_a")?, r.try_get("lon_b")?),
                    whitelist: r.try_get::<i64, _>("whitelist")? != 0,
                    comment: r.try_get("comment")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()?;
        let one: Vec<(i64, String)> = sqlx::query_as("SELECT dxcc, refno FROM iota_one_dxcc")
            .fetch_all(&self.db)
            .await?;
        Ok(Directory::new(groups, one))
    }

    /// QSOs with no IOTA reference that may count for a group.
    pub async fn suggestions(&self) -> Result<Vec<IotaSuggestion>, sqlx::Error> {
        let directory = self.directory().await?;
        if directory.is_empty() {
            return Ok(Vec::new());
        }
        // IOTA references QRZ.com gave in saved lookups.
        let callbook: HashMap<String, String> = sqlx::query_as(
            "SELECT callsign, json_extract(data, '$.iota') FROM callsign_lookups \
             WHERE source = 'qrz' AND COALESCE(json_extract(data, '$.iota'), '') <> ''",
        )
        .fetch_all(&self.db)
        .await?
        .into_iter()
        .collect();
        let rows = sqlx::query(
            "SELECT id, callsign, qso_date, band, mode, country, dxcc, grid FROM qsos \
             WHERE COALESCE(iota, '') = '' \
               AND id NOT IN (SELECT qso_id FROM iota_dismissed) \
             ORDER BY qso_date DESC, time_on DESC",
        )
        .fetch_all(&self.db)
        .await?;
        let mut out = Vec::new();
        for r in &rows {
            let callsign: String = r.try_get("callsign")?;
            let facts = QsoFacts {
                id: r.try_get("id")?,
                callbook_iota: callbook.get(&callsign.to_ascii_uppercase()).cloned(),
                callsign,
                qso_date: r.try_get("qso_date")?,
                band: r.try_get("band")?,
                mode: r.try_get("mode")?,
                country: r.try_get("country")?,
                dxcc: r.try_get("dxcc")?,
                grid: r.try_get("grid")?,
            };
            if let Some(s) = directory.suggest(&facts) {
                out.push(s);
            }
        }
        Ok(out)
    }

    /// Gives QSOs their IOTA references. Only QSOs with none are changed.
    pub async fn apply(&self, request: IotaApply) -> Result<IotaChanged, String> {
        let mut checked = Vec::new();
        for item in request.items {
            let refno = valid_refno(&item.refno)
                .ok_or_else(|| format!("'{}' isn't an IOTA reference", item.refno))?;
            checked.push((item.qso_id, refno));
        }
        let mut changed = 0;
        let mut tx = self.db.begin().await.map_err(|e| e.to_string())?;
        for (id, refno) in &checked {
            changed +=
                sqlx::query("UPDATE qsos SET iota = ? WHERE id = ? AND COALESCE(iota, '') = ''")
                    .bind(refno)
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| e.to_string())?
                    .rows_affected();
        }
        tx.commit().await.map_err(|e| e.to_string())?;
        if changed > 0 {
            self.events.publish(ServerEvent::LogChanged);
        }
        Ok(IotaChanged { changed })
    }

    /// Marks QSOs as not counting for IOTA (or, with `undo`, considers them again).
    pub async fn dismiss(&self, request: IotaDismiss) -> Result<IotaChanged, sqlx::Error> {
        let mut changed = 0;
        let mut tx = self.db.begin().await?;
        for id in &request.qso_ids {
            let sql = if request.undo {
                "DELETE FROM iota_dismissed WHERE qso_id = ?"
            } else {
                "INSERT OR IGNORE INTO iota_dismissed (qso_id) \
                 SELECT id FROM qsos WHERE id = ?"
            };
            changed += sqlx::query(sql)
                .bind(id)
                .execute(&mut *tx)
                .await?
                .rows_affected();
        }
        tx.commit().await?;
        Ok(IotaChanged { changed })
    }

    /// Considers every dismissed QSO again.
    pub async fn undismiss_all(&self) -> Result<IotaChanged, sqlx::Error> {
        let changed = sqlx::query("DELETE FROM iota_dismissed")
            .execute(&self.db)
            .await?
            .rows_affected();
        Ok(IotaChanged { changed })
    }
}

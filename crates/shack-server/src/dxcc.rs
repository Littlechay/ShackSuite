//! DXCC data held by the server: the loaded `cty.dat`, and an index of what the log has worked
//! used to give each spot and decode a status (ATNO, new band and so on) and its award needs.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde::Serialize;
use shackcore::awards::{self, AwardSettings, Candidate, Logged, Need, Refs, Tally, Tier};
use shackcore::dxcc::DxccTable;
use shackcore::geo::Position;
use shackcore::qrz::CallsignInfo;
use shackcore::qso::LoggedStation;
use shackcore::spot::{self, ModeGroup, Seen, Spot, SpotStatus};
use sqlx::{Row, SqlitePool};
use tokio::sync::Mutex;
use utoipa::ToSchema;

/// What is known about the loaded `cty.dat`.
#[derive(Debug, Clone, Default, Serialize, ToSchema)]
pub struct DxccStatus {
    pub loaded: bool,
    /// How many entities (including WAE-only areas) the file defines.
    pub entities: usize,
    /// When the file was loaded, ISO 8601 UTC.
    pub loaded_at: Option<String>,
}

/// What the log holds for one entity (or, without entity data, one callsign).
#[derive(Default)]
struct Slot {
    bands: HashSet<String>,
    groups: HashSet<ModeGroup>,
}

/// The log summarised for spot classification.
struct WorkedIndex {
    key: (i64, i64, String, usize),
    slots: HashMap<String, Slot>,
    /// Callsign to whether any of its QSOs is confirmed.
    calls: HashMap<String, bool>,
    tally: Tally,
}

#[derive(Default)]
struct Cache {
    table: Option<Arc<DxccTable>>,
    status: DxccStatus,
    loaded: bool,
    generation: usize,
    index: Option<Arc<WorkedIndex>>,
    settings: Option<AwardSettings>,
}

/// A station heard or spotted, to be given a [`Standing`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Station<'a> {
    pub call: &'a str,
    pub band: Option<&'a str>,
    pub mode: Option<&'a str>,
    /// The locator the station gave, if any.
    pub grid: Option<&'a str>,
    /// A spot comment, which may carry IOTA, SOTA or POTA references.
    pub comment: Option<&'a str>,
}

/// How a station stands against the log.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Standing {
    pub status: SpotStatus,
    pub country: Option<String>,
    pub needs: Vec<Need>,
    pub tier: Tier,
}

/// What else is known about a callsign: its saved callbook answer, and references from
/// recent spots of it (a park or summit an activator is on, which decodes never carry).
#[derive(Debug, Clone, Default)]
struct Context {
    callbook: Option<CallsignInfo>,
    refs: Refs,
}

/// How far back spots are searched for a station's references.
const REFS_MINUTES: i64 = 60;

/// Shared handle to the DXCC data.
#[derive(Clone)]
pub struct Dxcc {
    db: SqlitePool,
    cache: Arc<Mutex<Cache>>,
}

/// The slot key for a callsign: its entity's primary prefix, or the callsign itself when the
/// entity is unknown (prefixed so the two can't collide).
fn slot_key(table: Option<&DxccTable>, call: &str) -> (String, bool, Option<String>) {
    if let Some(e) = table.and_then(|t| t.lookup(call)) {
        if e.dxcc {
            return (format!("E:{}", e.prefix), true, Some(e.name.clone()));
        }
        return (format!("C:{call}"), false, Some(e.name.clone()));
    }
    (format!("C:{call}"), false, None)
}

impl Dxcc {
    pub fn new(db: SqlitePool) -> Self {
        Self {
            db,
            cache: Arc::default(),
        }
    }

    /// Loads the stored text on first use.
    async fn ensure_loaded(&self, cache: &mut Cache) -> Result<(), sqlx::Error> {
        if cache.loaded {
            return Ok(());
        }
        let row = sqlx::query("SELECT content, loaded_at FROM dxcc_data WHERE id = 1")
            .fetch_optional(&self.db)
            .await?;
        if let Some(row) = row {
            let content: String = row.try_get("content")?;
            match DxccTable::parse(&content) {
                Ok(table) => {
                    cache.status = DxccStatus {
                        loaded: true,
                        entities: table.len(),
                        loaded_at: row.try_get("loaded_at")?,
                    };
                    cache.table = Some(Arc::new(table));
                }
                Err(e) => eprintln!("stored cty.dat could not be read: {e}"),
            }
        }
        cache.loaded = true;
        Ok(())
    }

    pub async fn status(&self) -> Result<DxccStatus, sqlx::Error> {
        let mut cache = self.cache.lock().await;
        self.ensure_loaded(&mut cache).await?;
        Ok(cache.status.clone())
    }

    /// The loaded table, if any.
    pub async fn table(&self) -> Result<Option<Arc<DxccTable>>, sqlx::Error> {
        let mut cache = self.cache.lock().await;
        self.ensure_loaded(&mut cache).await?;
        Ok(cache.table.clone())
    }

    /// Parses and stores new Country Files text. A parse failure changes nothing.
    pub async fn load(&self, text: &str) -> Result<Result<DxccStatus, String>, sqlx::Error> {
        let table = match DxccTable::parse(text) {
            Ok(t) => t,
            Err(e) => return Ok(Err(e)),
        };
        sqlx::query(
            "INSERT INTO dxcc_data (id, content) VALUES (1, ?1) \
             ON CONFLICT (id) DO UPDATE SET content = ?1, \
             loaded_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        )
        .bind(text)
        .execute(&self.db)
        .await?;
        let loaded_at: String = sqlx::query_scalar("SELECT loaded_at FROM dxcc_data WHERE id = 1")
            .fetch_one(&self.db)
            .await?;
        let mut cache = self.cache.lock().await;
        cache.status = DxccStatus {
            loaded: true,
            entities: table.len(),
            loaded_at: Some(loaded_at),
        };
        cache.table = Some(Arc::new(table));
        cache.loaded = true;
        cache.generation += 1;
        cache.index = None;
        Ok(Ok(cache.status.clone()))
    }

    /// The award settings, read from the database on first use.
    async fn settings_in(&self, cache: &mut Cache) -> Result<AwardSettings, sqlx::Error> {
        if let Some(s) = &cache.settings {
            return Ok(s.clone());
        }
        let row = sqlx::query("SELECT * FROM award_settings WHERE id = 1")
            .fetch_one(&self.db)
            .await?;
        let awards: String = row.try_get("awards")?;
        let flag = |name: &str| row.try_get::<i64, _>(name).map(|v| v != 0);
        let settings = AwardSettings {
            awards: serde_json::from_str(&awards).unwrap_or_default(),
            confirm: awards::ConfirmSources {
                lotw: flag("confirm_lotw")?,
                card: flag("confirm_card")?,
                eqsl: flag("confirm_eqsl")?,
                qrz: flag("confirm_qrz")?,
            },
        }
        .validated();
        cache.settings = Some(settings.clone());
        Ok(settings)
    }

    pub async fn settings(&self) -> Result<AwardSettings, sqlx::Error> {
        let mut cache = self.cache.lock().await;
        self.settings_in(&mut cache).await
    }

    /// Saves new award settings; the next classification uses them.
    pub async fn put_settings(
        &self,
        settings: AwardSettings,
    ) -> Result<AwardSettings, sqlx::Error> {
        let settings = settings.validated();
        sqlx::query(
            "UPDATE award_settings SET awards = ?, confirm_lotw = ?, confirm_card = ?, \
             confirm_eqsl = ?, confirm_qrz = ? WHERE id = 1",
        )
        .bind(serde_json::to_string(&settings.awards).expect("awards serialise"))
        .bind(settings.confirm.lotw)
        .bind(settings.confirm.card)
        .bind(settings.confirm.eqsl)
        .bind(settings.confirm.qrz)
        .execute(&self.db)
        .await?;
        let mut cache = self.cache.lock().await;
        cache.settings = Some(settings.clone());
        cache.generation += 1;
        cache.index = None;
        Ok(settings)
    }

    /// The index of worked entities, rebuilt when the log, the table or the settings have
    /// changed.
    async fn index(&self, cache: &mut Cache) -> Result<Arc<WorkedIndex>, sqlx::Error> {
        let settings = self.settings_in(cache).await?;
        let (count, max_id, max_updated): (i64, i64, Option<String>) =
            sqlx::query_as("SELECT COUNT(*), COALESCE(MAX(id), 0), MAX(updated_at) FROM qsos")
                .fetch_one(&self.db)
                .await?;
        let key = (
            count,
            max_id,
            max_updated.unwrap_or_default(),
            cache.generation,
        );
        if let Some(index) = cache.index.as_ref().filter(|i| i.key == key) {
            return Ok(index.clone());
        }
        let c = settings.confirm;
        let mut confirmed = vec!["0".to_owned()];
        if c.card {
            confirmed.push("COALESCE(qsl_rcvd IN ('Y','V'), 0)".into());
        }
        if c.lotw {
            confirmed.push("COALESCE(lotw_qsl_rcvd IN ('Y','V'), 0)".into());
        }
        if c.eqsl {
            confirmed.push("COALESCE(eqsl_qsl_rcvd IN ('Y','V'), 0)".into());
        }
        if c.qrz {
            confirmed.push(
                "COALESCE(json_extract(extra_fields, '$.APP_QRZLOG_STATUS') = 'C', 0)".into(),
            );
        }
        let sql = format!(
            "SELECT callsign, band, mode, grid, state, iota, sota_ref, pota_ref, \
             json_extract(extra_fields, '$.CQZ') AS cqz, \
             json_extract(extra_fields, '$.ITUZ') AS ituz, \
             json_extract(extra_fields, '$.PFX') AS pfx, \
             ({}) AS confirmed FROM qsos",
            confirmed.join(" OR ")
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
            .fetch_all(&self.db)
            .await?;
        let table = cache.table.clone();
        let mut slots: HashMap<String, Slot> = HashMap::new();
        let mut calls: HashMap<String, bool> = HashMap::new();
        let mut tally = Tally::default();
        for row in &rows {
            let call: String = row.try_get("callsign")?;
            let band: Option<String> = row.try_get("band")?;
            let mode: String = row.try_get("mode")?;
            let confirmed = row.try_get::<i64, _>("confirmed")? != 0;
            let call = call.to_ascii_uppercase();
            let (slot_id, _, _) = slot_key(table.as_deref(), &call);
            let slot = slots.entry(slot_id).or_default();
            if let Some(band) = &band {
                slot.bands.insert(band.clone());
            }
            slot.groups.insert(ModeGroup::of(&mode));
            *calls.entry(call.clone()).or_default() |= confirmed;

            let entity = table.as_deref().and_then(|t| t.lookup(&call));
            let zone = |name: &str| -> Option<u8> {
                let v: Option<String> = row.try_get(name).ok().flatten();
                v.and_then(|v| v.trim().parse().ok())
            };
            let looked_up = table.as_deref().and_then(|t| t.zones(&call));
            let zones = match (zone("cqz"), zone("ituz"), looked_up) {
                (Some(cq), Some(itu), _) => Some((cq, itu)),
                (cq, itu, Some((lcq, litu))) => Some((cq.unwrap_or(lcq), itu.unwrap_or(litu))),
                _ => None,
            };
            let text = |name: &str| -> Option<String> {
                row.try_get::<Option<String>, _>(name)
                    .ok()
                    .flatten()
                    .map(|v| v.trim().to_ascii_uppercase())
                    .filter(|v| !v.is_empty())
            };
            let state: Option<String> = text("state");
            tally.add(Logged {
                entity: entity.filter(|e| e.dxcc).map(|e| e.prefix.clone()),
                band,
                mode,
                confirmed,
                zones,
                state: awards::was_state(entity, state.as_deref()),
                grid: text("grid").and_then(|g| awards::grid4(&g)),
                prefix: text("pfx").or_else(|| awards::wpx_prefix(&call)),
                refs: Refs {
                    iota: text("iota"),
                    sota: text("sota_ref"),
                    pota: text("pota_ref"),
                },
            });
        }
        let index = Arc::new(WorkedIndex {
            key,
            slots,
            calls,
            tally,
        });
        cache.index = Some(index.clone());
        Ok(index)
    }

    /// Saved callbook answers and recent spot references for some callsigns.
    async fn contexts(&self, calls: &[String]) -> Result<HashMap<String, Context>, sqlx::Error> {
        let mut out: HashMap<String, Context> = HashMap::new();
        let mut unique: Vec<&String> = calls.iter().collect();
        unique.sort();
        unique.dedup();
        for chunk in unique.chunks(400) {
            let mut q = sqlx::QueryBuilder::new(
                "SELECT callsign, data FROM callsign_lookups WHERE source = 'qrz' AND callsign IN (",
            );
            let mut list = q.separated(", ");
            for call in chunk {
                list.push_bind(call.as_str());
            }
            q.push(")");
            for row in q.build().fetch_all(&self.db).await? {
                let call: String = row.try_get("callsign")?;
                let data: String = row.try_get("data")?;
                if let Ok(info) = serde_json::from_str::<CallsignInfo>(&data) {
                    out.entry(call).or_default().callbook = Some(info);
                }
            }
            let mut q = sqlx::QueryBuilder::new(
                "SELECT dx_call, comment FROM spots WHERE comment IS NOT NULL AND received_at >= \
                 strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ",
            );
            q.push_bind(format!("-{REFS_MINUTES} minutes"));
            q.push(") AND dx_call IN (");
            let mut list = q.separated(", ");
            for call in chunk {
                list.push_bind(call.as_str());
            }
            q.push(") ORDER BY received_at DESC");
            for row in q.build().fetch_all(&self.db).await? {
                let call: String = row.try_get("dx_call")?;
                let comment: String = row.try_get("comment")?;
                let ctx = out.entry(call).or_default();
                ctx.refs = std::mem::take(&mut ctx.refs).or(Refs::in_text(&comment));
            }
        }
        Ok(out)
    }

    /// How some stations stand against the log, in the same order.
    pub async fn stand_all(&self, stations: &[Station<'_>]) -> Result<Vec<Standing>, sqlx::Error> {
        if stations.is_empty() {
            return Ok(Vec::new());
        }
        let mut cache = self.cache.lock().await;
        self.ensure_loaded(&mut cache).await?;
        let index = self.index(&mut cache).await?;
        let settings = self.settings_in(&mut cache).await?;
        let table = cache.table.clone();
        drop(cache);
        let calls: Vec<String> = stations
            .iter()
            .map(|s| s.call.trim().to_ascii_uppercase())
            .collect();
        let contexts = self.contexts(&calls).await?;
        Ok(stations
            .iter()
            .zip(&calls)
            .map(|(s, call)| {
                let (status, country) =
                    classify_with(&index, table.as_deref(), call, s.band, s.mode);
                let ctx = contexts.get(call).cloned().unwrap_or_default();
                let candidate = candidate(table.as_deref(), call, s, ctx);
                let needs = awards::needs(&candidate, &index.tally, &settings);
                let tier = awards::tier(&needs, status);
                Standing {
                    status,
                    country,
                    needs,
                    tier,
                }
            })
            .collect())
    }

    /// How a station stands against the log.
    pub async fn stand(&self, station: Station<'_>) -> Result<Standing, sqlx::Error> {
        Ok(self.stand_all(&[station]).await?.pop().unwrap_or_default())
    }

    /// Fills in each spot's status, needs and country from the log and the loaded `cty.dat`.
    pub async fn annotate(&self, spots: &mut [Spot]) -> Result<(), sqlx::Error> {
        if spots.is_empty() {
            return Ok(());
        }
        let table = self.table().await?;
        let standings = {
            let stations: Vec<Station> = spots
                .iter()
                .map(|s| Station {
                    call: &s.dx_call,
                    band: s.band.as_deref(),
                    mode: s.mode.as_deref(),
                    // The locator on a spot line is the spotter's, not the station's.
                    grid: None,
                    comment: s.comment.as_deref(),
                })
                .collect();
            self.stand_all(&stations).await?
        };
        for (spot, standing) in spots.iter_mut().zip(standings) {
            spot.position =
                Position::best(None, table.as_deref().and_then(|t| t.lookup(&spot.dx_call)));
            spot.status = standing.status;
            spot.country = standing.country;
            spot.needs = standing.needs;
            spot.tier = standing.tier;
        }
        Ok(())
    }
}

impl Dxcc {
    /// Where a station is: its locator if given, otherwise the middle of its DXCC entity.
    pub async fn position(
        &self,
        call: &str,
        grid: Option<&str>,
    ) -> Result<Option<Position>, sqlx::Error> {
        let table = self.table().await?;
        Ok(Position::best(
            grid,
            table.as_deref().and_then(|t| t.lookup(call)),
        ))
    }

    /// Fills in each logged station's position, and its country from `cty.dat` when loaded.
    pub async fn locate_stations(&self, stations: &mut [LoggedStation]) -> Result<(), sqlx::Error> {
        let table = self.table().await?;
        for station in stations {
            let entity = table.as_deref().and_then(|t| t.lookup(&station.callsign));
            if let Some(e) = entity {
                station.country = Some(e.name.clone());
            }
            station.position = Position::best(station.grid.as_deref(), entity);
        }
        Ok(())
    }
}

fn classify_with(
    index: &WorkedIndex,
    table: Option<&DxccTable>,
    call: &str,
    band: Option<&str>,
    mode: Option<&str>,
) -> (SpotStatus, Option<String>) {
    let call = call.to_ascii_uppercase();
    let (key, dxcc_entity, country) = slot_key(table, &call);
    let slot = index.slots.get(&key);
    let group = mode.map(ModeGroup::of);
    let status = spot::classify(Seen {
        dxcc_entity,
        entity_worked: slot.is_some(),
        // A spot with no band can't be a new band.
        entity_on_band: slot.is_some_and(|s| band.is_none_or(|b| s.bands.contains(b))),
        mode_known: group.is_some(),
        entity_in_mode: slot.zip(group).is_some_and(|(s, g)| s.groups.contains(&g)),
        call_worked: index.calls.contains_key(&call),
        call_confirmed: index.calls.get(&call).copied().unwrap_or(false),
    });
    (status, country)
}

/// What is known of a station, for working out its needs. A callbook answer is trusted for
/// the station's home: not when it is signing portable somewhere (`VP8/G4ABC`, `K1ABC/7`).
fn candidate<'a>(
    table: Option<&'a DxccTable>,
    call: &'a str,
    s: &Station<'a>,
    ctx: Context,
) -> Candidate<'a> {
    let entity = table.and_then(|t| t.lookup(call));
    let home = !call.contains('/')
        || call
            .split('/')
            .skip(1)
            .all(|p| ["P", "M", "QRP", "A"].contains(&p));
    let callbook = ctx.callbook.filter(|_| home);
    let cb_zones = callbook.as_ref().and_then(|c| {
        let cq = u8::try_from(c.cq_zone?).ok()?;
        let itu = u8::try_from(c.itu_zone?).ok()?;
        Some((cq, itu))
    });
    let grid = s
        .grid
        .and_then(awards::grid4)
        .or_else(|| callbook.as_ref()?.grid.as_deref().and_then(awards::grid4));
    let own = s.comment.map(Refs::in_text).unwrap_or_default();
    let mut refs = own.or(ctx.refs);
    if refs.iota.is_none() {
        refs.iota = callbook
            .as_ref()
            .and_then(|c| c.iota.clone())
            .map(|i| i.trim().to_ascii_uppercase())
            .filter(|i| !i.is_empty());
    }
    Candidate {
        call,
        entity,
        band: s.band,
        mode: s.mode,
        zones: cb_zones.or_else(|| table.and_then(|t| t.zones(call))),
        state: awards::was_state(entity, callbook.as_ref().and_then(|c| c.state.as_deref())),
        grid,
        refs,
    }
}

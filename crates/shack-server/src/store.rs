//! Database access for station settings and equipment, QSOs and ADIF import/export.
//!
//! Queries are runtime-checked, so building needs no database. The `qsos` table columns and
//! the fields of [`QsoData`] share names; a test in `tests/schema.rs` keeps them in step.

use std::collections::HashSet;

use futures_util::TryStreamExt;
use serde_json::{Map, Value};
use shackcore::adif::{self, ImportReport};
use shackcore::equipment::Equipment;
use shackcore::merge::{ImportMode, merge};
use shackcore::qso::{Count, LogSummary, LoggedStation, Qso, QsoChange, QsoData};
use shackcore::station::{StationSettings, StationSettingsInput};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection, SqlitePool, TypeInfo, ValueRef};

fn decode_error(message: impl Into<String>) -> sqlx::Error {
    sqlx::Error::Decode(message.into().into())
}

/// Reads the station settings, if they have been set.
pub async fn get_station(pool: &SqlitePool) -> Result<Option<StationSettings>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT callsign, grid_square, qth, country, dxcc, timezone, station_name, bands, \
         updated_at FROM station_settings WHERE id = 1",
    )
    .fetch_optional(pool)
    .await?;
    row.map(|r| {
        Ok(StationSettings {
            callsign: r.try_get("callsign")?,
            grid_square: r.try_get("grid_square")?,
            qth: r.try_get("qth")?,
            country: r.try_get("country")?,
            dxcc: r.try_get("dxcc")?,
            timezone: r.try_get("timezone")?,
            station_name: r.try_get("station_name")?,
            bands: r
                .try_get::<Option<String>, _>("bands")?
                .and_then(|json| serde_json::from_str(&json).ok())
                .unwrap_or_default(),
            updated_at: r.try_get("updated_at")?,
        })
    })
    .transpose()
}

/// Reads the station's equipment; the defaults when none has been saved.
pub async fn get_equipment(pool: &SqlitePool) -> Result<Equipment, sqlx::Error> {
    let doc: Option<String> = sqlx::query_scalar("SELECT doc FROM equipment WHERE id = 1")
        .fetch_optional(pool)
        .await?;
    match doc {
        Some(doc) => serde_json::from_str(&doc)
            .map_err(|e| decode_error(format!("stored equipment is unreadable: {e}"))),
        None => Ok(Equipment::default()),
    }
}

/// Saves the station's equipment (already checked).
pub async fn put_equipment(pool: &SqlitePool, equipment: &Equipment) -> Result<(), sqlx::Error> {
    let doc = serde_json::to_string(equipment).map_err(|e| decode_error(e.to_string()))?;
    sqlx::query(
        "INSERT INTO equipment (id, doc) VALUES (1, ?) \
         ON CONFLICT (id) DO UPDATE SET doc = excluded.doc",
    )
    .bind(doc)
    .execute(pool)
    .await?;
    Ok(())
}

/// Creates or replaces the station settings and returns what was stored.
pub async fn put_station(
    pool: &SqlitePool,
    input: &StationSettingsInput,
) -> Result<StationSettings, sqlx::Error> {
    sqlx::query(
        "INSERT INTO station_settings \
           (id, callsign, grid_square, qth, country, dxcc, timezone, station_name, bands) \
         VALUES (1, ?, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(id) DO UPDATE SET \
           callsign = excluded.callsign, grid_square = excluded.grid_square, \
           qth = excluded.qth, country = excluded.country, dxcc = excluded.dxcc, \
           timezone = excluded.timezone, station_name = excluded.station_name, \
           bands = COALESCE(excluded.bands, station_settings.bands)",
    )
    .bind(&input.callsign)
    .bind(&input.grid_square)
    .bind(&input.qth)
    .bind(&input.country)
    .bind(input.dxcc)
    .bind(&input.timezone)
    .bind(&input.station_name)
    // Left out, the bands stay as they were.
    .bind(
        input
            .bands
            .as_ref()
            .map(|b| serde_json::to_string(b).unwrap_or_else(|_| "[]".into())),
    )
    .execute(pool)
    .await?;
    get_station(pool)
        .await?
        .ok_or_else(|| decode_error("station settings missing after save"))
}

/// Inserts a QSO. `created_at` and `updated_at` override the database defaults when given
/// (ADIF import uses this to preserve the times from a Shack Suite export).
pub async fn insert_qso(
    conn: &mut SqliteConnection,
    data: &QsoData,
    created_at: Option<&str>,
    updated_at: Option<&str>,
) -> Result<i64, sqlx::Error> {
    let Value::Object(map) = serde_json::to_value(data).map_err(|e| decode_error(e.to_string()))?
    else {
        return Err(decode_error("QSO did not serialise to an object"));
    };

    let mut builder = sqlx::QueryBuilder::new("INSERT INTO qsos (");
    let mut columns = builder.separated(", ");
    for (name, value) in &map {
        if !value.is_null() {
            columns.push(name.as_str());
        }
    }
    if created_at.is_some() {
        columns.push("created_at");
    }
    if updated_at.is_some() {
        columns.push("updated_at");
    }
    builder.push(") VALUES (");
    let mut values = builder.separated(", ");
    for value in map.values() {
        match value {
            Value::Null => {}
            Value::String(s) => {
                values.push_bind(s.clone());
            }
            Value::Number(n) => match n.as_i64() {
                Some(i) => {
                    values.push_bind(i);
                }
                None => {
                    values.push_bind(n.as_f64());
                }
            },
            other => {
                values.push_bind(other.to_string());
            }
        }
    }
    if let Some(ts) = created_at {
        values.push_bind(ts.to_owned());
    }
    if let Some(ts) = updated_at {
        values.push_bind(ts.to_owned());
    }
    builder.push(") RETURNING id");

    builder.build().fetch_one(&mut *conn).await?.try_get("id")
}

fn row_to_qso(row: &SqliteRow) -> Result<Qso, sqlx::Error> {
    let mut map = Map::new();
    for name in QsoData::field_names() {
        let raw = row.try_get_raw(name.as_str())?;
        let value = if raw.is_null() {
            Value::Null
        } else {
            match raw.type_info().name() {
                "INTEGER" => Value::from(row.try_get::<i64, _>(name.as_str())?),
                "REAL" => Value::from(row.try_get::<f64, _>(name.as_str())?),
                _ => {
                    let text = row.try_get::<String, _>(name.as_str())?;
                    if name == "extra_fields" {
                        // Stored as JSON text.
                        serde_json::from_str(&text).map_err(|e| decode_error(e.to_string()))?
                    } else {
                        Value::from(text)
                    }
                }
            }
        };
        map.insert(name, value);
    }
    let data: QsoData =
        serde_json::from_value(Value::Object(map)).map_err(|e| decode_error(e.to_string()))?;
    Ok(Qso {
        id: row.try_get("id")?,
        data,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

/// Reads one QSO.
pub async fn get_qso(pool: &SqlitePool, id: i64) -> Result<Option<Qso>, sqlx::Error> {
    sqlx::query("SELECT * FROM qsos WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .map(|row| row_to_qso(&row))
        .transpose()
}

/// Changes the named fields of a stored QSO. Returns false if there is no such QSO.
pub async fn update_qso(
    pool: &SqlitePool,
    id: i64,
    data: &QsoData,
    fields: &[String],
) -> Result<bool, sqlx::Error> {
    if fields.is_empty() {
        return Ok(get_qso(pool, id).await?.is_some());
    }
    let mut conn = pool.acquire().await?;
    update_qso_fields(&mut conn, id, data, fields).await?;
    drop(conn);
    Ok(get_qso(pool, id).await?.is_some())
}

/// Deletes a QSO. Returns false if there was none with that id.
pub async fn delete_qso(pool: &SqlitePool, id: i64) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM qsos WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Reads a page of QSOs, newest first, and the total count.
/// Which QSOs to list. Empty fields don't restrict.
#[derive(Debug, Clone, Default)]
pub struct QsoFilter {
    /// A callsign, or a pattern with `*` and `?`. Without wildcards it matches the start.
    pub call: Option<String>,
    /// Only these bands.
    pub bands: Vec<String>,
    /// Only these modes; a QSO matches on its mode or its submode (`FT4` finds `MFSK`/`FT4`).
    pub modes: Vec<String>,
    /// Only QSOs on or after this date (`YYYY-MM-DD`).
    pub from: Option<String>,
    /// Only QSOs on or before this date.
    pub to: Option<String>,
    /// Text the country contains.
    pub country: Option<String>,
    /// `Some(true)`: only confirmed QSOs; `Some(false)`: only unconfirmed ones.
    pub confirmed: Option<bool>,
    /// Text found in the callsign, name, QTH, grid, state, comment, notes or a reference.
    pub text: Option<String>,
    /// Confirmation conditions, all of which must hold.
    pub qsl: Vec<QslCondition>,
    /// Only QSOs that would be a new confirmation: their DXCC entity (on their band, with
    /// [`Need::Band`]) isn't confirmed yet by any QSO, by the sources that count.
    pub need: Option<Need>,
}

/// What a new confirmation would be new for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// The DXCC entity.
    Entity,
    /// The DXCC entity on that band.
    Band,
}

/// A confirmation service, as the log filter names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QslService {
    Card,
    Lotw,
    Eqsl,
    Qrz,
    Clublog,
}

/// Where a QSO stands with one service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QslState {
    /// Nothing sent or uploaded.
    NotSent,
    /// Sent or uploaded.
    Sent,
    /// A card to send: requested by the other station (`R`) or queued (`Q`).
    ToSend,
    /// Confirmed (`Y` or `V`).
    Rcvd,
    /// Not confirmed.
    NotRcvd,
    /// Not confirmed, and not asked for either (no `R`): a confirmation still to chase.
    NotAsked,
    /// A confirmation was asked for and hasn't come (`QSL_RCVD` `R`).
    Requested,
}

/// One confirmation condition: `card:to_send`, `lotw:not_rcvd` and so on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QslCondition {
    pub service: QslService,
    pub state: QslState,
}

impl QslCondition {
    /// Reads `service:state`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (service, state) = text
            .trim()
            .split_once(':')
            .ok_or_else(|| format!("{text:?} should be service:state, such as lotw:rcvd"))?;
        let service = match service.trim().to_ascii_lowercase().as_str() {
            "card" | "qsl" => QslService::Card,
            "lotw" => QslService::Lotw,
            "eqsl" => QslService::Eqsl,
            "qrz" => QslService::Qrz,
            "clublog" => QslService::Clublog,
            other => return Err(format!("unknown QSL service {other:?}")),
        };
        let state = match state.trim().to_ascii_lowercase().as_str() {
            "not_sent" => QslState::NotSent,
            "sent" => QslState::Sent,
            "to_send" => QslState::ToSend,
            "rcvd" => QslState::Rcvd,
            "not_rcvd" => QslState::NotRcvd,
            "not_asked" => QslState::NotAsked,
            "requested" => QslState::Requested,
            other => return Err(format!("unknown QSL state {other:?}")),
        };
        if matches!(service, QslService::Qrz | QslService::Clublog)
            && matches!(state, QslState::ToSend | QslState::Requested)
        {
            return Err("QRZ and Club Log have no requests or queue".into());
        }
        Ok(Self { service, state })
    }

    /// The condition as SQL over the `qsos` columns. Fixed text only.
    fn sql(&self) -> &'static str {
        use QslService::*;
        use QslState::*;
        match (self.service, self.state) {
            (Card, NotSent) => "COALESCE(qsl_sent, '') IN ('', 'N')",
            (Card, Sent) => "qsl_sent = 'Y'",
            (Card, ToSend) => "qsl_sent IN ('R', 'Q')",
            (Card, Rcvd) => "qsl_rcvd IN ('Y', 'V')",
            (Card, NotRcvd) => "COALESCE(qsl_rcvd, '') NOT IN ('Y', 'V')",
            (Card, Requested) => "qsl_rcvd = 'R'",
            (Card, NotAsked) => "COALESCE(qsl_rcvd, '') NOT IN ('Y', 'V', 'R')",
            (Lotw, NotSent) => "COALESCE(lotw_qsl_sent, '') IN ('', 'N', 'R', 'Q')",
            (Lotw, Sent) => "lotw_qsl_sent = 'Y'",
            (Lotw, ToSend) => "lotw_qsl_sent IN ('R', 'Q')",
            (Lotw, Rcvd) => "lotw_qsl_rcvd IN ('Y', 'V')",
            (Lotw, NotRcvd) => "COALESCE(lotw_qsl_rcvd, '') NOT IN ('Y', 'V')",
            (Lotw, Requested) => "lotw_qsl_rcvd = 'R'",
            (Lotw, NotAsked) => "COALESCE(lotw_qsl_rcvd, '') NOT IN ('Y', 'V', 'R')",
            (Eqsl, NotSent) => "COALESCE(eqsl_qsl_sent, '') IN ('', 'N', 'R', 'Q')",
            (Eqsl, Sent) => "eqsl_qsl_sent = 'Y'",
            (Eqsl, ToSend) => "eqsl_qsl_sent IN ('R', 'Q')",
            (Eqsl, Rcvd) => "eqsl_qsl_rcvd IN ('Y', 'V')",
            (Eqsl, NotRcvd) => "COALESCE(eqsl_qsl_rcvd, '') NOT IN ('Y', 'V')",
            (Eqsl, Requested) => "eqsl_qsl_rcvd = 'R'",
            (Eqsl, NotAsked) => "COALESCE(eqsl_qsl_rcvd, '') NOT IN ('Y', 'V', 'R')",
            (Qrz, NotSent) => "COALESCE(qrz_upload_status, '') NOT IN ('Y', 'M')",
            (Qrz, Sent) => "qrz_upload_status IN ('Y', 'M')",
            (Qrz, Rcvd) => "COALESCE(json_extract(extra_fields, '$.APP_QRZLOG_STATUS') = 'C', 0)",
            (Qrz, NotRcvd) => {
                "NOT COALESCE(json_extract(extra_fields, '$.APP_QRZLOG_STATUS') = 'C', 0)"
            }
            (Qrz, ToSend | Requested) => "1",
            (Qrz, NotAsked) => {
                "NOT COALESCE(json_extract(extra_fields, '$.APP_QRZLOG_STATUS') = 'C', 0)"
            }
            (Clublog, NotSent) => "COALESCE(clublog_upload_status, '') NOT IN ('Y', 'M')",
            (Clublog, Sent) => "clublog_upload_status IN ('Y', 'M')",
            (Clublog, Rcvd) => {
                "COALESCE(json_extract(extra_fields, '$.APP_CLUBLOG_MATCH') = 'Y', 0)"
            }
            (Clublog, NotRcvd) => {
                "NOT COALESCE(json_extract(extra_fields, '$.APP_CLUBLOG_MATCH') = 'Y', 0)"
            }
            (Clublog, ToSend | Requested) => "1",
            (Clublog, NotAsked) => {
                "NOT COALESCE(json_extract(extra_fields, '$.APP_CLUBLOG_MATCH') = 'Y', 0)"
            }
        }
    }
}

/// How to order a list of QSOs. The QSO's id breaks ties, so paging is stable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QsoSort {
    /// Newest first (the default), or oldest first.
    #[default]
    Date,
    Callsign,
    Band,
    Mode,
    Country,
    Freq,
    Name,
    Grid,
}

impl QsoSort {
    pub fn parse(text: &str) -> Result<Self, String> {
        Ok(match text.trim().to_ascii_lowercase().as_str() {
            "" | "date" | "qso_date" => Self::Date,
            "call" | "callsign" => Self::Callsign,
            "band" => Self::Band,
            "mode" => Self::Mode,
            "country" => Self::Country,
            "freq" => Self::Freq,
            "name" => Self::Name,
            "grid" => Self::Grid,
            other => return Err(format!("can't sort by {other:?}")),
        })
    }

    fn order_by(self, descending: bool) -> String {
        let dir = if descending { "DESC" } else { "ASC" };
        let date = format!("qso_date {dir}, time_on {dir}, id {dir}");
        match self {
            Self::Date => date,
            // Bands sort by frequency, not alphabetically.
            Self::Band => format!(
                "CASE WHEN freq IS NULL THEN 1 ELSE 0 END, freq {dir}, band {dir}, qso_date DESC, \
                 time_on DESC, id DESC"
            ),
            other => {
                let column = match other {
                    Self::Callsign => "callsign",
                    Self::Mode => "COALESCE(submode, mode)",
                    Self::Country => "country",
                    Self::Freq => "freq",
                    Self::Name => "name",
                    _ => "grid",
                };
                // Blanks last whichever way.
                format!(
                    "CASE WHEN {column} IS NULL OR {column} = '' THEN 1 ELSE 0 END, \
                     {column} {dir}, qso_date DESC, time_on DESC, id DESC"
                )
            }
        }
    }
}

impl QsoFilter {
    pub fn is_empty(&self) -> bool {
        self.call.is_none()
            && self.bands.is_empty()
            && self.modes.is_empty()
            && self.from.is_none()
            && self.to.is_none()
            && self.country.is_none()
            && self.confirmed.is_none()
            && self.text.is_none()
            && self.qsl.is_empty()
            && self.need.is_none()
    }

    /// Adds the filter's conditions to a query that already has a `WHERE`. `confirmed` is
    /// the SQL expression for a confirmed QSO (see [`crate::dxcc::confirmed_sql`]).
    fn push(&self, q: &mut sqlx::QueryBuilder<sqlx::Sqlite>, confirmed: &str) {
        if let Some(call) = &self.call {
            q.push(" AND callsign LIKE ")
                .push_bind(crate::spots::like_pattern(call))
                .push(" ESCAPE '\\'");
        }
        if !self.bands.is_empty() {
            q.push(" AND LOWER(band) IN (");
            let mut sep = q.separated(", ");
            for b in &self.bands {
                sep.push_bind(b.to_ascii_lowercase());
            }
            sep.push_unseparated(")");
        }
        if !self.modes.is_empty() {
            for (column, first) in [("mode", true), ("submode", false)] {
                q.push(if first { " AND (UPPER(" } else { " OR UPPER(" })
                    .push(column)
                    .push(") IN (");
                let mut sep = q.separated(", ");
                for m in &self.modes {
                    sep.push_bind(m.to_ascii_uppercase());
                }
                sep.push_unseparated(")");
            }
            q.push(")");
        }
        if let Some(from) = &self.from {
            q.push(" AND qso_date >= ").push_bind(from.clone());
        }
        if let Some(to) = &self.to {
            q.push(" AND qso_date <= ").push_bind(to.clone());
        }
        if let Some(country) = &self.country {
            q.push(" AND country LIKE ")
                .push_bind(format!("%{}%", escape_like(country)))
                .push(" ESCAPE '\\'");
        }
        if let Some(yes) = self.confirmed {
            q.push(if yes { " AND (" } else { " AND NOT (" })
                .push(confirmed.to_owned())
                .push(")");
        }
        if let Some(text) = &self.text {
            let like = format!("%{}%", escape_like(text));
            q.push(" AND (");
            let mut sep = q.separated(" OR ");
            for column in [
                "callsign", "name", "qth", "grid", "state", "comment", "notes", "iota", "sota_ref",
                "pota_ref", "country",
            ] {
                sep.push(column)
                    .push_unseparated(" LIKE ")
                    .push_bind_unseparated(like.clone())
                    .push_unseparated(" ESCAPE '\\'");
            }
            q.push(")");
        }
        for c in &self.qsl {
            q.push(" AND (").push(c.sql()).push(")");
        }
        if let Some(need) = self.need {
            // The inner query's own columns (unqualified, as `confirmed` writes them) are the
            // other QSOs'; `qsos.` is the QSO being listed.
            q.push(
                " AND qsos.dxcc IS NOT NULL AND NOT EXISTS (SELECT 1 FROM qsos c \
                 WHERE c.dxcc = qsos.dxcc",
            );
            if need == Need::Band {
                q.push(" AND LOWER(c.band) = LOWER(qsos.band)");
            }
            q.push(" AND (").push(confirmed.to_owned()).push("))");
        }
    }
}

/// Escapes `%`, `_` and `\` for a `LIKE` pattern with escape character `\`.
fn escape_like(text: &str) -> String {
    let mut out = String::new();
    for c in text.trim().chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A page of QSOs matching a filter, newest first, with how many match and how many the log
/// holds in all.
pub async fn list_qsos(
    pool: &SqlitePool,
    filter: &QsoFilter,
    confirmed: &str,
    limit: i64,
    offset: i64,
) -> Result<(i64, i64, Vec<Qso>), sqlx::Error> {
    list_qsos_sorted(pool, filter, confirmed, QsoSort::Date, true, limit, offset).await
}

/// [`list_qsos`] in a chosen order.
pub async fn list_qsos_sorted(
    pool: &SqlitePool,
    filter: &QsoFilter,
    confirmed: &str,
    sort: QsoSort,
    descending: bool,
    limit: i64,
    offset: i64,
) -> Result<(i64, i64, Vec<Qso>), sqlx::Error> {
    let all: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM qsos")
        .fetch_one(pool)
        .await?;
    let matching = if filter.is_empty() {
        all
    } else {
        let mut q = sqlx::QueryBuilder::new("SELECT COUNT(*) FROM qsos WHERE 1 = 1");
        filter.push(&mut q, confirmed);
        q.build_query_scalar().fetch_one(pool).await?
    };
    let mut q = sqlx::QueryBuilder::new("SELECT * FROM qsos WHERE 1 = 1");
    filter.push(&mut q, confirmed);
    q.push(" ORDER BY ")
        .push(sort.order_by(descending))
        .push(" LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);
    let rows = q.build().fetch_all(pool).await?;
    let items = rows.iter().map(row_to_qso).collect::<Result<_, _>>()?;
    Ok((matching, all, items))
}

/// Which QSOs to summarise as stations.
#[derive(Debug, Clone, Default)]
pub struct StationFilter {
    /// Only QSOs on these bands (empty means all).
    pub bands: Vec<String>,
    /// Only QSOs in these modes (empty means all).
    pub modes: Vec<String>,
    /// Most stations returned.
    pub limit: i64,
}

fn push_station_filter(q: &mut sqlx::QueryBuilder<sqlx::Sqlite>, filter: &StationFilter) {
    for (column, values) in [("band", &filter.bands), ("mode", &filter.modes)] {
        if values.is_empty() {
            continue;
        }
        q.push(" AND ").push(column).push(" IN (");
        let mut sep = q.separated(", ");
        for v in values {
            sep.push_bind(v.clone());
        }
        sep.push_unseparated(")");
    }
}

/// The log summarised by callsign, most recently worked first, with the total number of
/// stations that match. Country and position are left for the caller, which has the DXCC data;
/// `country` holds the logged value meanwhile.
///
/// A station's locator is taken from its most recent QSO that has one, whatever the filter:
/// where a station is doesn't depend on which band it was worked on.
pub async fn list_logged_stations(
    pool: &SqlitePool,
    filter: &StationFilter,
) -> Result<(i64, Vec<LoggedStation>), sqlx::Error> {
    let mut count =
        sqlx::QueryBuilder::new("SELECT COUNT(DISTINCT callsign) FROM qsos WHERE 1 = 1");
    push_station_filter(&mut count, filter);
    let total: i64 = count.build_query_scalar().fetch_one(pool).await?;

    let mut q = sqlx::QueryBuilder::new(
        "SELECT q.callsign, COUNT(*) AS n, GROUP_CONCAT(DISTINCT q.band) AS bands, \
         MAX(q.qso_date) AS last_date, MAX(q.qso_date || q.time_on) AS last_at, \
         MAX(COALESCE(q.qsl_rcvd IN ('Y','V'), 0) OR COALESCE(q.lotw_qsl_rcvd IN ('Y','V'), 0) \
             OR COALESCE(q.eqsl_qsl_rcvd IN ('Y','V'), 0)) AS confirmed, \
         MAX(q.country) AS country, \
         (SELECT g.grid FROM qsos g WHERE g.callsign = q.callsign AND g.grid IS NOT NULL \
          ORDER BY g.qso_date DESC, g.time_on DESC LIMIT 1) AS grid \
         FROM qsos q WHERE 1 = 1",
    );
    push_station_filter(&mut q, filter);
    q.push(" GROUP BY q.callsign ORDER BY last_at DESC, q.callsign LIMIT ")
        .push_bind(filter.limit);
    let rows = q.build().fetch_all(pool).await?;
    let stations = rows
        .iter()
        .map(|row| {
            let bands: Option<String> = row.try_get("bands")?;
            Ok(LoggedStation {
                callsign: row.try_get("callsign")?,
                qsos: row.try_get("n")?,
                bands: bands
                    .map(|b| b.split(',').map(str::to_owned).collect())
                    .unwrap_or_default(),
                last_date: row.try_get("last_date")?,
                confirmed: row.try_get::<i64, _>("confirmed")? != 0,
                grid: row.try_get("grid")?,
                country: row.try_get("country")?,
                position: None,
            })
        })
        .collect::<Result<_, sqlx::Error>>()?;
    Ok((total, stations))
}

/// How an import treats QSOs that are already in the log.
#[derive(Debug, Clone, Copy)]
pub struct ImportOptions {
    /// What to do with a matching QSO.
    pub mode: ImportMode,
    /// Report what would happen without changing anything.
    pub dry_run: bool,
    /// How far apart (minutes) the start times of two QSOs may be and still be the same QSO.
    pub time_tolerance_minutes: i64,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            mode: ImportMode::default(),
            dry_run: false,
            time_tolerance_minutes: 5,
        }
    }
}

/// Finds the QSO already in the log that an incoming one describes: same callsign and mode,
/// the same band when both have one, and a start time within `tolerance_minutes`. Only QSOs
/// that were in the log before the import started (`id <= last_id`) can match, and each can be
/// claimed by one incoming record only, so two QSOs a minute apart in one file stay two QSOs.
/// Of the candidates, the closest in time wins.
async fn find_match(
    conn: &mut SqliteConnection,
    data: &QsoData,
    tolerance_minutes: i64,
    last_id: i64,
    claimed: &HashSet<i64>,
) -> Result<Option<Qso>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT * FROM qsos \
         WHERE callsign = ?1 AND mode = ?2 \
           AND (band IS NULL OR ?3 IS NULL OR band = ?3) \
           AND id <= ?7 \
           AND ABS(CAST(strftime('%s', qso_date || ' ' || time_on) AS INTEGER) \
                 - CAST(strftime('%s', ?4 || ' ' || ?5) AS INTEGER)) <= ?6 \
         ORDER BY ABS(CAST(strftime('%s', qso_date || ' ' || time_on) AS INTEGER) \
                    - CAST(strftime('%s', ?4 || ' ' || ?5) AS INTEGER)), id \
         LIMIT 50",
    )
    .bind(&data.callsign)
    .bind(&data.mode)
    .bind(&data.band)
    .bind(&data.qso_date)
    .bind(&data.time_on)
    .bind(tolerance_minutes * 60)
    .bind(last_id)
    .fetch_all(&mut *conn)
    .await?;
    for row in rows {
        let qso = row_to_qso(&row)?;
        if !claimed.contains(&qso.id) {
            return Ok(Some(qso));
        }
    }
    Ok(None)
}

/// Writes the named fields of `data` to an existing QSO.
async fn update_qso_fields(
    conn: &mut SqliteConnection,
    id: i64,
    data: &QsoData,
    fields: &[String],
) -> Result<(), sqlx::Error> {
    let Value::Object(map) = serde_json::to_value(data).map_err(|e| decode_error(e.to_string()))?
    else {
        return Err(decode_error("QSO did not serialise to an object"));
    };
    let mut builder = sqlx::QueryBuilder::new("UPDATE qsos SET ");
    let mut set = builder.separated(", ");
    for name in fields {
        match map.get(name) {
            None | Some(Value::Null) => {
                set.push(format!("{name} = NULL"));
            }
            Some(Value::String(s)) => {
                set.push(format!("{name} = "))
                    .push_bind_unseparated(s.clone());
            }
            Some(Value::Number(n)) => match n.as_i64() {
                Some(i) => {
                    set.push(format!("{name} = ")).push_bind_unseparated(i);
                }
                None => {
                    set.push(format!("{name} = "))
                        .push_bind_unseparated(n.as_f64());
                }
            },
            Some(other) => {
                set.push(format!("{name} = "))
                    .push_bind_unseparated(other.to_string());
            }
        }
    }
    builder.push(" WHERE id = ").push_bind(id);
    builder.build().execute(&mut *conn).await?;
    Ok(())
}

/// Why an ADIF import failed as a whole.
#[derive(Debug)]
pub enum ImportError {
    /// The file isn't valid ADIF. Nothing was imported.
    Parse(String),
    /// A database error. Nothing was imported.
    Db(sqlx::Error),
}

impl From<sqlx::Error> for ImportError {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

/// Imports an ADIF file in a single transaction: all of it, or nothing if the database fails.
/// Individual unusable records are skipped and reported rather than failing the import.
/// With `dry_run` the transaction is rolled back, so the report shows what would happen.
pub async fn import_adif(
    pool: &SqlitePool,
    bytes: &[u8],
    options: ImportOptions,
) -> Result<ImportReport, ImportError> {
    let parsed = adif::parse(bytes).map_err(ImportError::Parse)?;
    let mut report = ImportReport {
        dry_run: options.dry_run,
        total_records: parsed.records.len() as u64,
        incomplete_final_record: parsed.incomplete_final_record,
        ..ImportReport::default()
    };

    let mut tx = pool.begin().await?;
    let last_id: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(id), 0) FROM qsos")
        .fetch_one(&mut *tx)
        .await?;
    let mut claimed: HashSet<i64> = HashSet::new();
    for (index, record) in parsed.records.iter().enumerate() {
        let n = index + 1;
        let imported = match adif::record_to_qso(record) {
            Ok(imported) => imported,
            Err(errors) => {
                report.invalid += 1;
                report.note(format!("record {n}: skipped: {}", errors.join("; ")));
                continue;
            }
        };
        for warning in &imported.warnings {
            report.note(format!("record {n}: {warning}"));
        }
        for name in &imported.preserved_fields {
            *report.preserved_fields.entry(name.clone()).or_insert(0) += 1;
        }

        let existing = find_match(
            &mut tx,
            &imported.data,
            options.time_tolerance_minutes,
            last_id,
            &claimed,
        )
        .await?;
        let Some(existing) = existing else {
            insert_qso(
                &mut tx,
                &imported.data,
                imported.created_at.as_deref(),
                imported.updated_at.as_deref(),
            )
            .await?;
            report.imported += 1;
            continue;
        };

        claimed.insert(existing.id);
        if options.mode == ImportMode::Skip {
            report.skipped_duplicates += 1;
            continue;
        }
        let result = merge(&existing.data, &imported.data, options.mode);
        if result.changed.is_empty() {
            report.unchanged += 1;
            continue;
        }
        update_qso_fields(&mut tx, existing.id, &result.merged, &result.changed).await?;
        report.updated += 1;
        for field in result.changed {
            *report.field_updates.entry(field).or_insert(0) += 1;
        }
    }
    if options.dry_run {
        tx.rollback().await?;
    } else {
        tx.commit().await?;
    }
    Ok(report)
}

/// What applying the QRZ logbook's confirmations did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfirmationsApplied {
    /// Records QRZ sent.
    pub records: u64,
    /// QSOs newly marked confirmed by QRZ.
    pub confirmed: u64,
    /// QSOs already marked.
    pub already: u64,
    /// Records with no matching QSO in the log (they are not added).
    pub not_in_log: u64,
    /// Records that couldn't be read.
    pub invalid: u64,
    /// The highest `APP_QRZLOG_LOGID` among the records, for fetching the next page.
    pub max_logid: Option<u64>,
    /// The QSOs marked.
    pub ids: Vec<i64>,
}

/// Marks QSOs confirmed on the QRZ logbook (`APP_QRZLOG_STATUS` `C`) from records QRZ sent.
/// Only QSOs already in the log are changed, matched as an import matches them; nothing is
/// added, and no other field is touched, so a confirmed QSO isn't sent back to QRZ as changed.
pub async fn apply_qrz_confirmations(
    pool: &SqlitePool,
    adif_text: &str,
    time_tolerance_minutes: i64,
) -> Result<ConfirmationsApplied, ImportError> {
    let parsed = adif::parse(adif_text.as_bytes()).map_err(ImportError::Parse)?;
    let mut out = ConfirmationsApplied::default();
    let mut tx = pool.begin().await?;
    let last_id: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(id), 0) FROM qsos")
        .fetch_one(&mut *tx)
        .await?;
    let mut claimed: HashSet<i64> = HashSet::new();
    for record in &parsed.records {
        out.records += 1;
        let Ok(imported) = adif::record_to_qso(record) else {
            out.invalid += 1;
            continue;
        };
        let extra = imported.data.extra_fields.clone().unwrap_or_default();
        let field = |name: &str| {
            extra
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.trim().to_owned())
        };
        if let Some(id) = field("APP_QRZLOG_LOGID").and_then(|v| v.parse::<u64>().ok()) {
            out.max_logid = Some(out.max_logid.map_or(id, |m| m.max(id)));
        }
        if !field("APP_QRZLOG_STATUS").is_some_and(|v| v.eq_ignore_ascii_case("C")) {
            continue;
        }
        let Some(existing) = find_match(
            &mut tx,
            &imported.data,
            time_tolerance_minutes,
            last_id,
            &claimed,
        )
        .await?
        else {
            out.not_in_log += 1;
            continue;
        };
        claimed.insert(existing.id);
        let had = existing
            .data
            .extra_fields
            .as_ref()
            .and_then(|e| e.get("APP_QRZLOG_STATUS"))
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("C"));
        if had {
            out.already += 1;
            continue;
        }
        let mut query = String::from(
            "UPDATE qsos SET extra_fields = json_set(COALESCE(extra_fields, '{}'), \
             '$.APP_QRZLOG_STATUS', 'C'",
        );
        let date = field("APP_QRZLOG_QSLDATE");
        if date.is_some() {
            query.push_str(", '$.APP_QRZLOG_QSLDATE', ?2");
        }
        query.push_str(") WHERE id = ?1");
        let mut q = sqlx::query(sqlx::AssertSqlSafe(query)).bind(existing.id);
        if let Some(date) = date {
            q = q.bind(date);
        }
        q.execute(&mut *tx).await?;
        out.confirmed += 1;
        out.ids.push(existing.id);
    }
    tx.commit().await?;
    Ok(out)
}

/// Exports the whole log as ADIF, oldest QSO first.
pub async fn export_adif(pool: &SqlitePool) -> Result<String, sqlx::Error> {
    let created: String = sqlx::query_scalar("SELECT strftime('%Y%m%d %H%M%S', 'now')")
        .fetch_one(pool)
        .await?;
    let mut out = adif::write_header(env!("CARGO_PKG_VERSION"), &created);
    let mut rows = sqlx::query("SELECT * FROM qsos ORDER BY qso_date, time_on, id").fetch(pool);
    while let Some(row) = rows.try_next().await? {
        out.push_str(&adif::write_record(&row_to_qso(&row)?));
    }
    Ok(out)
}

/// Totals for the QSOs a filter selects.
pub async fn summarise_qsos(
    pool: &SqlitePool,
    filter: &QsoFilter,
    confirmed: &str,
) -> Result<LogSummary, sqlx::Error> {
    let mut q = sqlx::QueryBuilder::new(format!(
        "SELECT COUNT(*) AS qsos, COUNT(DISTINCT callsign) AS calls, \
         COUNT(DISTINCT UPPER(country)) AS countries, \
         COALESCE(SUM(CASE WHEN ({confirmed}) THEN 1 ELSE 0 END), 0) AS confirmed, \
         COUNT(DISTINCT qso_date) AS days, MIN(qso_date) AS first, MAX(qso_date) AS last \
         FROM qsos WHERE 1 = 1"
    ));
    filter.push(&mut q, confirmed);
    let row = q.build().fetch_one(pool).await?;
    let counts = |sql: &str, limit: i64| {
        let mut q = sqlx::QueryBuilder::new(sql.to_owned());
        filter.push(&mut q, confirmed);
        q.push(" GROUP BY k ORDER BY ")
            .push(if sql.contains("qso_date AS k") {
                "k DESC"
            } else {
                "n DESC, k"
            })
            .push(" LIMIT ")
            .push_bind(limit);
        q
    };
    let read = |rows: Vec<SqliteRow>| -> Result<Vec<Count>, sqlx::Error> {
        rows.iter()
            .map(|r| {
                Ok(Count {
                    key: r.try_get::<Option<String>, _>("k")?.unwrap_or_default(),
                    count: r.try_get("n")?,
                })
            })
            .collect()
    };
    let bands = read(
        counts(
            "SELECT LOWER(COALESCE(band, '')) AS k, COUNT(*) AS n FROM qsos WHERE 1 = 1",
            40,
        )
        .build()
        .fetch_all(pool)
        .await?,
    )?;
    let modes = read(
        counts(
            "SELECT UPPER(COALESCE(submode, mode)) AS k, COUNT(*) AS n FROM qsos WHERE 1 = 1",
            40,
        )
        .build()
        .fetch_all(pool)
        .await?,
    )?;
    let by_day = read(
        counts(
            "SELECT qso_date AS k, COUNT(*) AS n FROM qsos WHERE 1 = 1",
            60,
        )
        .build()
        .fetch_all(pool)
        .await?,
    )?;
    Ok(LogSummary {
        qsos: row.try_get("qsos")?,
        callsigns: row.try_get("calls")?,
        countries: row.try_get("countries")?,
        confirmed: row.try_get("confirmed")?,
        days: row.try_get("days")?,
        first_date: row.try_get("first")?,
        last_date: row.try_get("last")?,
        bands: bands.into_iter().filter(|c| !c.key.is_empty()).collect(),
        modes,
        by_day,
    })
}

/// Why a batch of changes was refused. Nothing was changed.
#[derive(Debug)]
pub enum BatchError {
    /// A change that isn't allowed or isn't valid, with why.
    Invalid(String),
    Db(sqlx::Error),
}

impl From<sqlx::Error> for BatchError {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

/// Applies confirmation changes to many QSOs in one transaction: all or nothing. Returns how
/// many QSOs were changed and, for each, the changed fields as they were before, so the batch
/// can be undone. QSOs that no longer exist are skipped.
pub async fn apply_batch(
    pool: &SqlitePool,
    items: &[QsoChange],
) -> Result<(i64, Vec<QsoChange>), BatchError> {
    use shackcore::qso::BATCH_FIELDS;
    use shackcore::validate::Strictness;
    for item in items {
        if let Some(bad) = item
            .changes
            .keys()
            .find(|k| !BATCH_FIELDS.contains(&k.as_str()))
        {
            return Err(BatchError::Invalid(format!(
                "{bad} can't be changed in a batch; only confirmation fields can"
            )));
        }
    }
    let mut tx = pool.begin().await?;
    let mut previous = Vec::new();
    for item in items {
        if item.changes.is_empty() {
            continue;
        }
        let Some(row) = sqlx::query("SELECT * FROM qsos WHERE id = ?")
            .bind(item.id)
            .fetch_optional(&mut *tx)
            .await?
        else {
            continue;
        };
        let existing = row_to_qso(&row)?;
        let Value::Object(mut merged) =
            serde_json::to_value(&existing.data).map_err(|e| decode_error(e.to_string()))?
        else {
            return Err(decode_error("QSO did not serialise to an object").into());
        };
        let before: Map<String, Value> = item
            .changes
            .keys()
            .map(|k| (k.clone(), merged.get(k).cloned().unwrap_or(Value::Null)))
            .collect();
        merged.extend(item.changes.clone());
        let mut data: QsoData = serde_json::from_value(Value::Object(merged))
            .map_err(|e| BatchError::Invalid(e.to_string()))?;
        data.normalise(Strictness::Strict).map_err(|errors| {
            BatchError::Invalid(format!("QSO {}: {}", item.id, errors.join("; ")))
        })?;
        let fields: Vec<String> = item.changes.keys().cloned().collect();
        update_qso_fields(&mut tx, item.id, &data, &fields).await?;
        previous.push(QsoChange {
            id: item.id,
            changes: before,
        });
    }
    tx.commit().await?;
    Ok((previous.len() as i64, previous))
}

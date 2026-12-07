//! Database access for DX cluster spots and the cluster connection settings.

use shackcore::cluster::ClusterSettings;
use shackcore::spot::{self, ParsedSpot, Spot, SpotStatus, Worked};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

/// Columns of a spot plus whether the log already holds the station. The subqueries use the
/// `(callsign, band, mode)` index on `qsos`.
macro_rules! spot_select {
    () => {
        "SELECT s.id, s.source, s.spotter, s.dx_call, s.freq_khz, s.band, \
         s.mode, s.comment, s.grid, s.spot_time, s.received_at, \
         EXISTS (SELECT 1 FROM qsos q WHERE q.callsign = s.dx_call) AS wb, \
         EXISTS (SELECT 1 FROM qsos q WHERE q.callsign = s.dx_call AND q.band = s.band) AS wbb, \
         EXISTS (SELECT 1 FROM qsos q WHERE q.callsign = s.dx_call AND q.band = s.band \
                 AND q.mode = s.mode) AS wbbm \
         FROM spots s"
    };
}

fn row_to_spot(row: &SqliteRow) -> Result<Spot, sqlx::Error> {
    Ok(Spot {
        id: row.try_get("id")?,
        source: row.try_get("source")?,
        spotter: row.try_get("spotter")?,
        dx_call: row.try_get("dx_call")?,
        freq_khz: row.try_get("freq_khz")?,
        band: row.try_get("band")?,
        mode: row.try_get("mode")?,
        comment: row.try_get("comment")?,
        spotter_grid: row.try_get("grid")?,
        spot_time: row.try_get("spot_time")?,
        received_at: row.try_get("received_at")?,
        worked: Worked {
            before: row.try_get::<i64, _>("wb")? != 0,
            on_band: row.try_get::<i64, _>("wbb")? != 0,
            on_band_mode: row.try_get::<i64, _>("wbbm")? != 0,
        },
        status: SpotStatus::default(),
        needs: Vec::new(),
        tier: Default::default(),
        watch: None,
        suspect: None,
        country: None,
        position: None,
    })
}

/// Reads the cluster settings (the row always exists; migration 0003 creates it).
pub async fn get_cluster_settings(pool: &SqlitePool) -> Result<ClusterSettings, sqlx::Error> {
    let row = sqlx::query("SELECT * FROM cluster_settings WHERE id = 1")
        .fetch_one(pool)
        .await?;
    let commands: String = row.try_get("login_commands")?;
    Ok(ClusterSettings {
        host: row.try_get("host")?,
        port: u16::try_from(row.try_get::<i64, _>("port")?).unwrap_or(7300),
        login_callsign: row.try_get("login_callsign")?,
        auto_connect: row.try_get::<i64, _>("auto_connect")? != 0,
        login_commands: serde_json::from_str(&commands).unwrap_or_default(),
        retention_hours: u32::try_from(row.try_get::<i64, _>("retention_hours")?).unwrap_or(24),
    })
}

/// Replaces the cluster settings. The caller has already validated them.
pub async fn put_cluster_settings(
    pool: &SqlitePool,
    s: &ClusterSettings,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE cluster_settings SET host = ?, port = ?, login_callsign = ?, auto_connect = ?, \
         login_commands = ?, retention_hours = ? WHERE id = 1",
    )
    .bind(&s.host)
    .bind(i64::from(s.port))
    .bind(&s.login_callsign)
    .bind(i64::from(s.auto_connect))
    .bind(serde_json::to_string(&s.login_commands).unwrap_or_else(|_| "[]".into()))
    .bind(i64::from(s.retention_hours))
    .execute(pool)
    .await?;
    Ok(())
}

/// Stores a spot the node sent, working out its band, mode and full timestamp. Returns the
/// stored spot, or `None` if it repeats one already held.
///
/// A spot listed in answer to `sh/dx` gives its date, which is used as it is.
///
/// A cluster spot carries only `HHMM`, so the date is today's, unless that would put the
/// spot more than ten minutes in the future (a spot from just before midnight UTC arriving
/// just after it), in which case it was yesterday.
pub async fn insert_spot(
    pool: &SqlitePool,
    parsed: &ParsedSpot,
) -> Result<Option<Spot>, sqlx::Error> {
    let hhmm = parsed
        .time_hhmm
        .as_deref()
        .map(|t| format!("{}:{}", &t[..2], &t[2..]));
    // A spot listed by `sh/dx` carries its own date.
    let dated = match (parsed.date.as_deref(), hhmm.as_deref()) {
        (Some(date), Some(time)) => Some(format!("{date}T{time}:00Z")),
        _ => None,
    };
    let spot_time: String = if let Some(t) = dated {
        t
    } else {
        sqlx::query_scalar(
            "SELECT CASE WHEN c > strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '+10 minutes') \
                THEN strftime('%Y-%m-%dT%H:%M:%SZ', c, '-1 day') ELSE c END \
         FROM (SELECT strftime('%Y-%m-%dT', 'now') \
                      || COALESCE(?1, strftime('%H:%M', 'now')) || ':00Z' AS c)",
        )
        .bind(hhmm)
        .fetch_one(pool)
        .await?
    };

    let comment = (!parsed.comment.is_empty()).then_some(parsed.comment.as_str());
    let result = sqlx::query(
        "INSERT OR IGNORE INTO spots \
         (source, spotter, dx_call, freq_khz, band, mode, comment, grid, spot_time) \
         VALUES ('cluster', ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&parsed.spotter)
    .bind(&parsed.dx_call)
    .bind(parsed.freq_khz)
    .bind(spot::band_for_khz(parsed.freq_khz))
    .bind(spot::infer_mode(&parsed.comment, parsed.freq_khz))
    .bind(comment)
    .bind(&parsed.grid)
    .bind(&spot_time)
    .execute(pool)
    .await?;
    if result.rows_affected() == 0 {
        return Ok(None);
    }
    let row = sqlx::query(concat!(spot_select!(), " WHERE s.id = ?"))
        .bind(result.last_insert_rowid())
        .fetch_one(pool)
        .await?;
    row_to_spot(&row).map(Some)
}

/// Which spots to list.
#[derive(Debug, Clone, Default)]
pub struct SpotFilter {
    /// Only these bands (empty means all).
    pub bands: Vec<String>,
    /// Only these modes (empty means all).
    pub modes: Vec<String>,
    /// A callsign, or a pattern with `*` and `?`. Without wildcards it matches the start.
    pub call: Option<String>,
    /// Only spots from the last this-many minutes.
    pub max_age_minutes: Option<i64>,
    /// Page size.
    pub limit: i64,
}

/// Turns a user's callsign pattern into a SQL `LIKE` pattern (escape character `\`).
pub(crate) fn like_pattern(pattern: &str) -> String {
    let mut out = String::new();
    for c in pattern.trim().to_ascii_uppercase().chars() {
        match c {
            '*' => out.push('%'),
            '?' => out.push('_'),
            '%' | '_' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    if !pattern.contains(['*', '?']) {
        out.push('%');
    }
    out
}

/// Adds ` AND s.<column> IN (...)` for a fixed column name.
fn in_list(q: &mut sqlx::QueryBuilder<sqlx::Sqlite>, column: &'static str, values: &[String]) {
    if values.is_empty() {
        return;
    }
    q.push(" AND s.").push(column).push(" IN (");
    let mut sep = q.separated(", ");
    for v in values {
        sep.push_bind(v.clone());
    }
    sep.push_unseparated(")");
}

/// Lists spots, newest first.
pub async fn list_spots(pool: &SqlitePool, filter: &SpotFilter) -> Result<Vec<Spot>, sqlx::Error> {
    let mut q = sqlx::QueryBuilder::new(concat!(spot_select!(), " WHERE 1 = 1"));
    in_list(&mut q, "band", &filter.bands);
    in_list(&mut q, "mode", &filter.modes);
    if let Some(call) = filter.call.as_deref().filter(|c| !c.trim().is_empty()) {
        q.push(" AND s.dx_call LIKE ")
            .push_bind(like_pattern(call))
            .push(" ESCAPE '\\'");
    }
    if let Some(minutes) = filter.max_age_minutes {
        q.push(" AND s.spot_time >= strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ")
            .push_bind(format!("-{minutes} minutes"))
            .push(")");
    }
    q.push(" ORDER BY s.spot_time DESC, s.id DESC LIMIT ")
        .push_bind(filter.limit);
    let rows = q.build().fetch_all(pool).await?;
    rows.iter().map(row_to_spot).collect()
}

/// Deletes spots older than `retention_hours`. Returns how many went.
pub async fn purge_spots(pool: &SqlitePool, retention_hours: u32) -> Result<u64, sqlx::Error> {
    let result =
        sqlx::query("DELETE FROM spots WHERE spot_time < strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?)")
            .bind(format!("-{retention_hours} hours"))
            .execute(pool)
            .await?;
    Ok(result.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::like_pattern;

    #[test]
    fn patterns_become_like_patterns() {
        assert_eq!(like_pattern("vp8*"), "VP8%");
        assert_eq!(like_pattern("G4?BC"), "G4_BC");
        assert_eq!(like_pattern("ZL"), "ZL%");
        assert_eq!(like_pattern("50%_"), "50\\%\\_%");
    }
}

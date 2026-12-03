//! Database access for station settings, QSOs and ADIF import/export.
//!
//! Queries are runtime-checked, so building needs no database. The `qsos` table columns and
//! the fields of [`QsoData`] share names; a test in `tests/schema.rs` keeps them in step.

use futures_util::TryStreamExt;
use serde_json::{Map, Value};
use shackcore::adif::{self, ImportReport};
use shackcore::qso::{Qso, QsoData};
use shackcore::station::{StationSettings, StationSettingsInput};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection, SqlitePool, TypeInfo, ValueRef};

fn decode_error(message: impl Into<String>) -> sqlx::Error {
    sqlx::Error::Decode(message.into().into())
}

/// Reads the station settings, if they have been set.
pub async fn get_station(pool: &SqlitePool) -> Result<Option<StationSettings>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT callsign, grid_square, qth, country, dxcc, timezone, station_name, updated_at \
         FROM station_settings WHERE id = 1",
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
            updated_at: r.try_get("updated_at")?,
        })
    })
    .transpose()
}

/// Creates or replaces the station settings and returns what was stored.
pub async fn put_station(
    pool: &SqlitePool,
    input: &StationSettingsInput,
) -> Result<StationSettings, sqlx::Error> {
    sqlx::query(
        "INSERT INTO station_settings \
           (id, callsign, grid_square, qth, country, dxcc, timezone, station_name) \
         VALUES (1, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(id) DO UPDATE SET \
           callsign = excluded.callsign, grid_square = excluded.grid_square, \
           qth = excluded.qth, country = excluded.country, dxcc = excluded.dxcc, \
           timezone = excluded.timezone, station_name = excluded.station_name",
    )
    .bind(&input.callsign)
    .bind(&input.grid_square)
    .bind(&input.qth)
    .bind(&input.country)
    .bind(input.dxcc)
    .bind(&input.timezone)
    .bind(&input.station_name)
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
                _ => Value::from(row.try_get::<String, _>(name.as_str())?),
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

/// Reads a page of QSOs, newest first, and the total count.
pub async fn list_qsos(
    pool: &SqlitePool,
    limit: i64,
    offset: i64,
) -> Result<(i64, Vec<Qso>), sqlx::Error> {
    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM qsos")
        .fetch_one(pool)
        .await?;
    let rows = sqlx::query(
        "SELECT * FROM qsos ORDER BY qso_date DESC, time_on DESC, id DESC LIMIT ? OFFSET ?",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;
    let items = rows.iter().map(row_to_qso).collect::<Result<_, _>>()?;
    Ok((total, items))
}

/// True if the log already holds this QSO: same callsign, date, start time, band and mode.
async fn qso_exists(conn: &mut SqliteConnection, data: &QsoData) -> Result<bool, sqlx::Error> {
    let found: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM qsos \
         WHERE callsign = ? AND qso_date = ? AND time_on = ? AND mode = ? AND band IS ? \
         LIMIT 1",
    )
    .bind(&data.callsign)
    .bind(&data.qso_date)
    .bind(&data.time_on)
    .bind(&data.mode)
    .bind(&data.band)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(found.is_some())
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
pub async fn import_adif(pool: &SqlitePool, bytes: &[u8]) -> Result<ImportReport, ImportError> {
    let parsed = adif::parse(bytes).map_err(ImportError::Parse)?;
    let mut report = ImportReport {
        total_records: parsed.records.len() as u64,
        incomplete_final_record: parsed.incomplete_final_record,
        ..ImportReport::default()
    };

    let mut tx = pool.begin().await?;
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
        for name in &imported.ignored_fields {
            *report.ignored_fields.entry(name.clone()).or_insert(0) += 1;
        }
        if qso_exists(&mut tx, &imported.data).await? {
            report.skipped_duplicates += 1;
            continue;
        }
        insert_qso(
            &mut tx,
            &imported.data,
            imported.created_at.as_deref(),
            imported.updated_at.as_deref(),
        )
        .await?;
        report.imported += 1;
    }
    tx.commit().await?;
    Ok(report)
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

//! Tests for schema v1 (`migrations/0001_initial_schema.sql`) and the migration runner.

use std::path::PathBuf;

use shack_server::db;
use sqlx::SqlitePool;

async fn migrated_pool() -> SqlitePool {
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    pool
}

/// Inserts a QSO with only the columns the schema requires, plus a band.
async fn insert_qso(pool: &SqlitePool, callsign: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO qsos (callsign, mode, qso_date, time_on, band) \
         VALUES (?, 'SSB', '2026-12-03', '05:30:00', '20m')",
    )
    .bind(callsign)
    .execute(pool)
    .await
    .map(|_| ())
}

async fn count_qsos(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM qsos")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn migration_creates_the_expected_tables() {
    let pool = migrated_pool().await;
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_master \
         WHERE type = 'table' AND name IN ('qsos', 'station_settings', 'contests') \
         ORDER BY name",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(tables, ["contests", "qsos", "station_settings"]);
}

#[tokio::test]
async fn migrating_twice_is_harmless() {
    let pool = migrated_pool().await;
    assert_eq!(db::schema_version(&pool).await.unwrap(), 22);

    db::migrate(&pool).await.unwrap();
    assert_eq!(db::schema_version(&pool).await.unwrap(), 22);
}

#[tokio::test]
async fn a_minimal_qso_gets_sensible_defaults() {
    let pool = migrated_pool().await;
    insert_qso(&pool, "K1ABC").await.unwrap();

    let (source, created_at, updated_at): (String, String, String) =
        sqlx::query_as("SELECT source, created_at, updated_at FROM qsos")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(source, "manual");
    // ISO 8601 UTC with milliseconds, e.g. 2026-12-03T05:30:00.123Z
    for timestamp in [created_at, updated_at] {
        assert_eq!(timestamp.len(), 24, "unexpected timestamp {timestamp}");
        assert!(timestamp.ends_with('Z'), "unexpected timestamp {timestamp}");
    }
}

#[tokio::test]
async fn a_qso_requires_callsign_mode_date_and_time() {
    let pool = migrated_pool().await;
    let incomplete = [
        "INSERT INTO qsos (mode, qso_date, time_on) VALUES ('SSB', '2026-12-03', '05:30:00')",
        "INSERT INTO qsos (callsign, qso_date, time_on) VALUES ('K1ABC', '2026-12-03', '05:30:00')",
        "INSERT INTO qsos (callsign, mode, time_on) VALUES ('K1ABC', 'SSB', '05:30:00')",
        "INSERT INTO qsos (callsign, mode, qso_date) VALUES ('K1ABC', 'SSB', '2026-12-03')",
    ];
    for statement in incomplete {
        assert!(
            sqlx::query(statement).execute(&pool).await.is_err(),
            "should have been rejected: {statement}"
        );
    }
    assert_eq!(count_qsos(&pool).await, 0);
}

#[tokio::test]
async fn strict_tables_reject_values_of_the_wrong_type() {
    let pool = migrated_pool().await;
    let result = sqlx::query(
        "INSERT INTO qsos (callsign, mode, qso_date, time_on, freq) \
         VALUES ('K1ABC', 'SSB', '2026-12-03', '05:30:00', 'not a number')",
    )
    .execute(&pool)
    .await;
    assert!(result.is_err());
}

#[tokio::test]
async fn updating_a_qso_refreshes_updated_at() {
    let pool = migrated_pool().await;
    let stale = "2000-01-01T00:00:00.000Z";
    sqlx::query(
        "INSERT INTO qsos (callsign, mode, qso_date, time_on, updated_at) \
         VALUES ('K1ABC', 'CW', '2026-12-03', '05:30:00', ?)",
    )
    .bind(stale)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query("UPDATE qsos SET name = 'Alex' WHERE callsign = 'K1ABC'")
        .execute(&pool)
        .await
        .unwrap();

    let updated_at: String = sqlx::query_scalar("SELECT updated_at FROM qsos")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_ne!(updated_at, stale);
}

#[tokio::test]
async fn an_explicit_updated_at_is_respected() {
    let pool = migrated_pool().await;
    insert_qso(&pool, "K1ABC").await.unwrap();

    let restored = "2019-06-01T12:00:00.000Z";
    sqlx::query("UPDATE qsos SET updated_at = ?")
        .bind(restored)
        .execute(&pool)
        .await
        .unwrap();

    let updated_at: String = sqlx::query_scalar("SELECT updated_at FROM qsos")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(updated_at, restored);
}

#[tokio::test]
async fn a_qso_can_only_reference_an_existing_contest() {
    let pool = migrated_pool().await;
    let insert = |contest_id: i64| {
        let pool = pool.clone();
        async move {
            sqlx::query(
                "INSERT INTO qsos (callsign, mode, qso_date, time_on, contest_id) \
                 VALUES ('K1ABC', 'SSB', '2026-12-03', '05:30:00', ?)",
            )
            .bind(contest_id)
            .execute(&pool)
            .await
        }
    };

    assert!(insert(999).await.is_err(), "no such contest");

    let contest_id: i64 = sqlx::query_scalar(
        "INSERT INTO contests (contest_name, instance_label) \
         VALUES ('CQ WW SSB', 'CQ WW SSB 2026') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    insert(contest_id).await.unwrap();
}

#[tokio::test]
async fn contest_instance_labels_are_unique() {
    let pool = migrated_pool().await;
    let insert = "INSERT INTO contests (contest_name, instance_label) \
                  VALUES ('CQ WW SSB', 'CQ WW SSB 2026')";
    sqlx::query(insert).execute(&pool).await.unwrap();
    assert!(sqlx::query(insert).execute(&pool).await.is_err());
}

#[tokio::test]
async fn station_settings_holds_at_most_one_row() {
    let pool = migrated_pool().await;
    sqlx::query("INSERT INTO station_settings (id, callsign) VALUES (1, 'ZL1ABC')")
        .execute(&pool)
        .await
        .unwrap();

    let second_id = sqlx::query("INSERT INTO station_settings (id, callsign) VALUES (2, 'ZL1XYZ')")
        .execute(&pool)
        .await;
    assert!(second_id.is_err(), "only id 1 is allowed");

    let duplicate = sqlx::query("INSERT INTO station_settings (id, callsign) VALUES (1, 'ZL1XYZ')")
        .execute(&pool)
        .await;
    assert!(duplicate.is_err(), "id 1 already exists");
}

/// A database file in the system temp folder that is removed (with its WAL files) when dropped.
struct TempDatabase(PathBuf);

impl TempDatabase {
    fn new() -> Self {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        Self(std::env::temp_dir().join(format!("shack-test-{}-{unique}.db", std::process::id())))
    }
}

impl Drop for TempDatabase {
    fn drop(&mut self) {
        for suffix in ["", "-wal", "-shm"] {
            let mut path = self.0.clone().into_os_string();
            path.push(suffix);
            let _ = std::fs::remove_file(path);
        }
    }
}

#[tokio::test]
async fn data_and_schema_version_survive_reopening_the_file() {
    let database = TempDatabase::new();

    let pool = db::open(&database.0).await.unwrap();
    db::migrate(&pool).await.unwrap();
    insert_qso(&pool, "K1ABC").await.unwrap();
    pool.close().await;

    // A second start must accept the already-applied migration (its checksum is verified).
    let pool = db::open(&database.0).await.unwrap();
    db::migrate(&pool).await.unwrap();
    assert_eq!(db::schema_version(&pool).await.unwrap(), 22);
    assert_eq!(count_qsos(&pool).await, 1);
    pool.close().await;
}

#[tokio::test]
async fn qso_data_fields_match_the_table_columns() {
    let pool = migrated_pool().await;
    let mut columns: Vec<String> = sqlx::query_scalar("SELECT name FROM pragma_table_info('qsos')")
        .fetch_all(&pool)
        .await
        .unwrap();
    columns.retain(|c| !["id", "created_at", "updated_at"].contains(&c.as_str()));
    columns.sort();

    let mut fields = shackcore::qso::QsoData::field_names();
    fields.sort();
    assert_eq!(fields, columns);
}

#[tokio::test]
async fn migration_15_moves_qsl_routes_out_of_extra_fields() {
    let pool = db::open_in_memory().await.unwrap();
    db::migrate_to(&pool, 14).await.unwrap();
    sqlx::query(
        "INSERT INTO qsos (callsign, mode, qso_date, time_on, band, extra_fields) VALUES \
         ('G4ABC', 'SSB', '2026-01-01', '10:00:00', '20m', \
          '{\"QSL_SENT_VIA\":\"b\",\"QSL_VIA\":\"M0OXO\",\"CQZ\":\"14\"}'), \
         ('G4ABD', 'SSB', '2026-01-01', '10:00:00', '20m', '{\"QSL_RCVD_VIA\":\"x\"}'), \
         ('G4ABE', 'SSB', '2026-01-01', '10:00:00', '20m', NULL)",
    )
    .execute(&pool)
    .await
    .unwrap();
    db::migrate(&pool).await.unwrap();
    type Row = (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT callsign, qsl_sent_via, qsl_rcvd_via, qsl_via, extra_fields FROM qsos \
             ORDER BY callsign",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        rows,
        vec![
            (
                "G4ABC".into(),
                Some("B".into()),
                None,
                Some("M0OXO".into()),
                Some("{\"CQZ\":\"14\"}".into())
            ),
            ("G4ABD".into(), None, None, None, None),
            ("G4ABE".into(), None, None, None, None),
        ]
    );
}

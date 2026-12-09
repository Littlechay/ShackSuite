use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use shack_server::{AppState, db};
use shackcore::adif::ImportReport;
use tower::ServiceExt;

async fn new_app() -> Router {
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    shack_server::app(AppState::new(pool))
}

async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    body: impl Into<Body>,
) -> (StatusCode, Vec<u8>) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .body(body.into())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, bytes.to_vec())
}

async fn send_json(app: &Router, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let (status, bytes) = send(app, method, uri, body.to_string()).await;
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

async fn get_json(app: &Router, uri: &str) -> (StatusCode, Value) {
    let (status, bytes) = send(app, "GET", uri, Body::empty()).await;
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn valid_qso() -> Value {
    json!({
        "callsign": "g4abc",
        "band": "20M",
        "freq": 14.074,
        "mode": "ft8",
        "qso_date": "2026-01-31",
        "time_on": "12:34",
        "grid": "io91wm"
    })
}

#[tokio::test]
async fn station_settings_start_empty_then_can_be_saved_and_replaced() {
    let app = new_app().await;
    let (status, body) = get_json(&app, "/api/v1/station").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body["error"].is_string());

    let (status, body) = send_json(
        &app,
        "PUT",
        "/api/v1/station",
        json!({"callsign": "g4abc", "grid_square": "io91wm", "dxcc": 223}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["callsign"], "G4ABC");
    assert_eq!(body["grid_square"], "IO91wm");

    let (status, body) = send_json(
        &app,
        "PUT",
        "/api/v1/station",
        json!({"callsign": "G4XYZ", "qth": "Leeds"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["callsign"], "G4XYZ");
    assert_eq!(
        body["grid_square"],
        Value::Null,
        "PUT replaces the settings"
    );

    let (_, body) = get_json(&app, "/api/v1/station").await;
    assert_eq!(body["qth"], "Leeds");
}

#[tokio::test]
async fn station_bands_are_kept_when_left_out() {
    let app = new_app().await;
    let (status, body) = send_json(
        &app,
        "PUT",
        "/api/v1/station",
        json!({"callsign": "ZL1OSC", "bands": ["20m", "80m", "2m"]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["bands"], json!(["80m", "20m", "2m"]));

    // An older client that knows nothing of bands mustn't wipe them.
    let (_, body) = send_json(
        &app,
        "PUT",
        "/api/v1/station",
        json!({"callsign": "ZL1OSC", "qth": "Nelson"}),
    )
    .await;
    assert_eq!(body["bands"], json!(["80m", "20m", "2m"]));

    // An empty list clears the choice: every band is shown again.
    let (_, body) = send_json(
        &app,
        "PUT",
        "/api/v1/station",
        json!({"callsign": "ZL1OSC", "bands": []}),
    )
    .await;
    assert_eq!(body["bands"], json!([]));
}

#[tokio::test]
async fn invalid_station_settings_are_rejected() {
    let app = new_app().await;
    for body in [
        json!({"callsign": ""}),
        json!({"callsign": "G4ABC", "grid_square": "zz"}),
        json!({"callsign": "G4ABC", "bogus": 1}),
        json!({"callsign": "G4ABC", "bands": ["21m"]}),
        json!({"qth": "no callsign"}),
    ] {
        let (status, response) = send_json(&app, "PUT", "/api/v1/station", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{response}");
        assert!(response["error"].is_string());
    }
}

#[tokio::test]
async fn a_qso_can_be_created_and_fetched() {
    let app = new_app().await;
    let (status, created) = send_json(&app, "POST", "/api/v1/qsos", valid_qso()).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["id"], 1);
    assert_eq!(created["callsign"], "G4ABC");
    assert_eq!(created["band"], "20m");
    assert_eq!(created["mode"], "FT8");
    assert_eq!(created["time_on"], "12:34:00");
    assert_eq!(created["grid"], "IO91wm");
    assert_eq!(created["freq"], 14.074);
    assert_eq!(created["source"], "manual");
    assert_eq!(created["rst_sent"], Value::Null);
    assert!(created["created_at"].as_str().unwrap().ends_with('Z'));

    let (status, fetched) = get_json(&app, "/api/v1/qsos/1").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);
}

#[tokio::test]
async fn invalid_qsos_are_rejected_with_a_message() {
    let app = new_app().await;
    let cases = [
        ("missing band and freq", {
            let mut q = valid_qso();
            q.as_object_mut().unwrap().remove("band");
            q.as_object_mut().unwrap().remove("freq");
            q
        }),
        ("bad date", {
            let mut q = valid_qso();
            q["qso_date"] = json!("2026-02-30");
            q
        }),
        ("unknown field", {
            let mut q = valid_qso();
            q["bogus"] = json!(1);
            q
        }),
        ("missing callsign", {
            let mut q = valid_qso();
            q.as_object_mut().unwrap().remove("callsign");
            q
        }),
        ("negative frequency", {
            let mut q = valid_qso();
            q["freq"] = json!(-1.0);
            q
        }),
        ("unknown contest", {
            let mut q = valid_qso();
            q["contest_id"] = json!(99);
            q
        }),
    ];
    for (name, body) in cases {
        let (status, response) = send_json(&app, "POST", "/api/v1/qsos", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{name}: {response}");
        assert!(response["error"].is_string(), "{name}");
    }
    let (status, _) = send(&app, "POST", "/api/v1/qsos", "not json").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (_, list) = get_json(&app, "/api/v1/qsos").await;
    assert_eq!(list["total"], 0, "rejected QSOs must not be stored");
}

#[tokio::test]
async fn unknown_qso_is_not_found() {
    let app = new_app().await;
    let (status, body) = get_json(&app, "/api/v1/qsos/42").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body["error"].is_string());
}

#[tokio::test]
async fn qsos_list_newest_first_with_paging() {
    let app = new_app().await;
    for (i, date) in ["2026-01-01", "2026-01-03", "2026-01-02"]
        .iter()
        .enumerate()
    {
        let mut q = valid_qso();
        q["qso_date"] = json!(date);
        q["callsign"] = json!(format!("G4AB{i}"));
        let (status, _) = send_json(&app, "POST", "/api/v1/qsos", q).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let (status, list) = get_json(&app, "/api/v1/qsos").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["total"], 3);
    assert_eq!(list["limit"], 100);
    let dates: Vec<&str> = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["qso_date"].as_str().unwrap())
        .collect();
    assert_eq!(dates, ["2026-01-03", "2026-01-02", "2026-01-01"]);

    let (_, page) = get_json(&app, "/api/v1/qsos?limit=1&offset=1").await;
    assert_eq!(page["total"], 3);
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    assert_eq!(page["items"][0]["qso_date"], "2026-01-02");

    let (_, clamped) = get_json(&app, "/api/v1/qsos?limit=100000&offset=-5").await;
    assert_eq!(clamped["limit"], 1000);
    assert_eq!(clamped["offset"], 0);
}

const SAMPLE_ADIF: &str = "Sample\n<ADIF_VER:5>3.1.4\n<EOH>\n\
<CALL:5>G4ABC<QSO_DATE:8>20260131<TIME_ON:4>1234<BAND:3>20m<MODE:3>FT8<FREQ:6>14.074<GRIDSQUARE:6>IO91wm<EOR>\n\
<CALL:5>DL1XX<QSO_DATE:8>20260201<TIME_ON:6>010203<BAND:3>40m<MODE:2>CW<MY_UNKNOWN:1>x<EOR>\n\
<QSO_DATE:8>20260202<TIME_ON:4>0000<BAND:3>20m<MODE:3>FT8<EOR>\n";

#[tokio::test]
async fn adif_import_reports_what_it_did_and_skips_duplicates() {
    let app = new_app().await;
    let (status, bytes) = send(&app, "POST", "/api/v1/adif/import", SAMPLE_ADIF).await;
    assert_eq!(status, StatusCode::OK);
    let report: ImportReport = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(report.total_records, 3);
    assert_eq!(report.imported, 2);
    assert_eq!(report.invalid, 1);
    assert_eq!(report.skipped_duplicates, 0);
    assert_eq!(report.preserved_fields.get("MY_UNKNOWN"), Some(&1));
    assert!(report.messages.iter().any(|m| m.starts_with("record 3")));

    let (_, list) = get_json(&app, "/api/v1/qsos").await;
    assert_eq!(list["total"], 2);
    assert_eq!(list["items"][0]["source"], "adif_import");
    assert_eq!(list["items"][1]["time_on"], "12:34:00");

    // The default mode finds the same QSOs and has nothing to add.
    let (_, bytes) = send(&app, "POST", "/api/v1/adif/import", SAMPLE_ADIF).await;
    let again: ImportReport = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(again.imported, 0);
    assert_eq!(again.unchanged, 2);
    assert_eq!(again.invalid, 1);

    // Skip mode reports them as skipped.
    let (_, bytes) = send(&app, "POST", "/api/v1/adif/import?mode=skip", SAMPLE_ADIF).await;
    let skipped: ImportReport = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(skipped.imported, 0);
    assert_eq!(skipped.skipped_duplicates, 2);
}

#[tokio::test]
async fn adif_import_rejects_a_malformed_file_without_importing_anything() {
    let app = new_app().await;
    let (status, bytes) = send(
        &app,
        "POST",
        "/api/v1/adif/import",
        "<CALL:5>G4ABC<EOR><CALL>oops<EOR>",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(body["error"].as_str().unwrap().contains("ADIF"));
    let (_, list) = get_json(&app, "/api/v1/qsos").await;
    assert_eq!(list["total"], 0);
}

#[tokio::test]
async fn adif_export_contains_the_log() {
    let app = new_app().await;
    send_json(&app, "POST", "/api/v1/qsos", valid_qso()).await;

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/adif/export")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let disposition = response.headers()["content-disposition"]
        .to_str()
        .unwrap()
        .to_owned();
    assert!(disposition.contains("shack-suite.adi"));
    let text = String::from_utf8(
        response
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(text.contains("<ADIF_VER:5>3.1.4"));
    assert!(text.contains("<PROGRAMID:10>ShackSuite"));
    assert!(text.contains("<CALL:5>G4ABC"));
    assert!(text.contains("<QSO_DATE:8>20260131"));
    assert!(text.contains("<TIME_ON:6>123400"));
    assert!(text.contains("<EOR>"));
}

#[tokio::test]
async fn export_then_import_into_a_fresh_log_gives_the_same_qsos() {
    let source = new_app().await;
    let mut full = valid_qso();
    full["tx_power"] = json!(50.0);
    full["dxcc"] = json!(223);
    full["lotw_qsl_rcvd"] = json!("y");
    full["lotw_rcvd_date"] = json!("2026-02-02");
    full["name"] = json!("Jürgen");
    send_json(&source, "POST", "/api/v1/qsos", full).await;
    let mut second = valid_qso();
    second["callsign"] = json!("DL1XX");
    second["qso_date"] = json!("2026-01-30");
    send_json(&source, "POST", "/api/v1/qsos", second).await;

    let (status, exported) = send(&source, "GET", "/api/v1/adif/export", Body::empty()).await;
    assert_eq!(status, StatusCode::OK);

    let target = new_app().await;
    let (status, bytes) = send(&target, "POST", "/api/v1/adif/import", exported).await;
    assert_eq!(status, StatusCode::OK);
    let report: ImportReport = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(report.imported, 2, "{report:?}");
    assert_eq!(report.invalid, 0);
    assert!(report.preserved_fields.is_empty());

    // Ids are assigned in import order (oldest first), so compare by callsign.
    let by_call = |list: &Value| -> Vec<Value> {
        let mut items: Vec<Value> = list["items"].as_array().unwrap().clone();
        items.sort_by_key(|q| q["callsign"].as_str().unwrap().to_owned());
        for q in &mut items {
            q.as_object_mut().unwrap().remove("id");
        }
        items
    };
    let (_, a) = get_json(&source, "/api/v1/qsos").await;
    let (_, b) = get_json(&target, "/api/v1/qsos").await;
    assert_eq!(by_call(&a), by_call(&b));
}

#[tokio::test]
async fn openapi_describes_the_new_endpoints() {
    let app = new_app().await;
    let (_, doc) = get_json(&app, "/api/v1/openapi.json").await;
    for (path, method) in [
        ("/api/v1/station", "get"),
        ("/api/v1/station", "put"),
        ("/api/v1/qsos", "get"),
        ("/api/v1/qsos", "post"),
        ("/api/v1/qsos/{id}", "get"),
        ("/api/v1/adif/import", "post"),
        ("/api/v1/adif/export", "get"),
    ] {
        assert!(doc["paths"][path][method].is_object(), "{method} {path}");
    }
    for schema in [
        "Qso",
        "QsoData",
        "QsoList",
        "StationSettings",
        "ImportReport",
        "ErrorResponse",
    ] {
        assert!(doc["components"]["schemas"][schema].is_object(), "{schema}");
    }
}

async fn send_with_origin(
    app: &Router,
    method: &str,
    uri: &str,
    origin: &str,
) -> axum::response::Response {
    app.clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .header("origin", origin)
                .body(Body::from(valid_qso().to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn web_pages_from_other_origins_cannot_use_the_api() {
    let app = new_app().await;
    for origin in ["https://evil.example", "http://localhost:3000", "null"] {
        let response = send_with_origin(&app, "POST", "/api/v1/qsos", origin).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{origin}");
    }
    let (_, list) = get_json(&app, "/api/v1/qsos").await;
    assert_eq!(
        list["total"], 0,
        "a blocked request must not write anything"
    );
}

#[tokio::test]
async fn the_desktop_client_origins_are_allowed_with_cors_headers() {
    let app = new_app().await;
    for origin in [
        "http://tauri.localhost",
        "tauri://localhost",
        "http://localhost:1420",
    ] {
        let response = send_with_origin(&app, "POST", "/api/v1/qsos", origin).await;
        assert_eq!(response.status(), StatusCode::CREATED, "{origin}");
        assert_eq!(response.headers()["access-control-allow-origin"], origin);
    }

    let preflight =
        send_with_origin(&app, "OPTIONS", "/api/v1/qsos", "http://tauri.localhost").await;
    assert!(preflight.status().is_success());
    assert!(
        preflight
            .headers()
            .contains_key("access-control-allow-methods")
    );
}

#[tokio::test]
async fn import_keeps_fields_the_app_does_not_use_and_export_writes_them_back() {
    let app = new_app().await;
    let adif = "<ADIF_VER:5>3.1.4<PROGRAMID:4>Test<EOH>\n\
        <CALL:5>ZL1AA<QSO_DATE:8>20260131<TIME_ON:4>2330<QSO_DATE_OFF:8>20260201<TIME_OFF:4>0010\
        <BAND:3>20m<MODE:3>SSB<CONT:2>OC<COMMENT:16>Nice\r\nsignal! 73<CQZ:2>32<ITUZ:2>60\
        <APP_QRZLOG_LOGID:4>9001<EOR>\n";
    let (status, bytes) = send(&app, "POST", "/api/v1/adif/import", adif).await;
    assert_eq!(status, StatusCode::OK);
    let report: ImportReport = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(report.imported, 1, "{report:?}");
    assert!(report.messages.is_empty(), "{:?}", report.messages);
    assert_eq!(report.preserved_fields.len(), 3);
    assert!(!report.preserved_fields.contains_key("PROGRAMID"));

    let (_, qso) = get_json(&app, "/api/v1/qsos/1").await;
    assert_eq!(qso["continent"], "OC");
    assert_eq!(qso["qso_date_off"], "2026-02-01");
    assert_eq!(qso["comment"], "Nice\r\nsignal! 73");
    assert_eq!(qso["extra_fields"]["CQZ"], "32");
    assert_eq!(qso["extra_fields"]["APP_QRZLOG_LOGID"], "9001");

    let (_, exported) = send(&app, "GET", "/api/v1/adif/export", Body::empty()).await;
    let text = String::from_utf8(exported).unwrap();
    assert!(text.contains("<CQZ:2>32"));
    assert!(text.contains("<ITUZ:2>60"));
    assert!(text.contains("<APP_QRZLOG_LOGID:4>9001"));
    assert!(text.contains("<QSO_DATE_OFF:8>20260201"));
    assert!(text.contains("<CONT:2>OC"));
}

async fn import(app: &Router, query: &str, adif: &str) -> ImportReport {
    let (status, bytes) = send(
        app,
        "POST",
        &format!("/api/v1/adif/import{query}"),
        adif.to_owned(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    serde_json::from_slice(&bytes).unwrap()
}

/// A QSO typed in by hand, and what an online logbook later says about the same contact.
async fn app_with_typed_qso() -> Router {
    let app = new_app().await;
    let mut typed = valid_qso();
    typed["rst_sent"] = json!("59");
    typed["name"] = json!("Typed by me");
    let (status, _) = send_json(&app, "POST", "/api/v1/qsos", typed).await;
    assert_eq!(status, StatusCode::CREATED);
    app
}

// Same contact as `valid_qso`, 56 seconds later, as an online logbook might record it.
const FROM_SERVICE: &str = "<CALL:5>G4ABC<QSO_DATE:8>20260131<TIME_ON:6>123456<BAND:3>20m<MODE:3>FT8\
    <NAME:7>Service<RST_SENT:2>57<COUNTRY:7>England<LOTW_QSL_RCVD:1>Y<LOTW_QSLRDATE:8>20260202\
    <CQZ:2>14<EOR>";

#[tokio::test]
async fn merge_adds_new_information_without_replacing_what_is_there() {
    let app = app_with_typed_qso().await;
    let report = import(&app, "", FROM_SERVICE).await;
    assert_eq!(
        (report.imported, report.updated, report.unchanged),
        (0, 1, 0),
        "{report:?}"
    );
    for field in ["country", "lotw_qsl_rcvd", "lotw_rcvd_date", "extra_fields"] {
        assert_eq!(
            report.field_updates.get(field),
            Some(&1),
            "{field}: {report:?}"
        );
    }
    assert!(!report.field_updates.contains_key("name"));

    let (_, list) = get_json(&app, "/api/v1/qsos").await;
    assert_eq!(list["total"], 1, "the match must not create a second QSO");
    let qso = &list["items"][0];
    assert_eq!(qso["name"], "Typed by me");
    assert_eq!(qso["rst_sent"], "59");
    assert_eq!(qso["time_on"], "12:34:00", "identity is unchanged");
    assert_eq!(qso["source"], "manual");
    assert_eq!(qso["country"], "England");
    assert_eq!(qso["lotw_qsl_rcvd"], "Y");
    assert_eq!(qso["lotw_rcvd_date"], "2026-02-02");
    assert_eq!(qso["extra_fields"]["CQZ"], "14");

    // Importing it again has nothing left to add.
    let again = import(&app, "", FROM_SERVICE).await;
    assert_eq!((again.updated, again.unchanged), (0, 1));
}

#[tokio::test]
async fn overwrite_lets_the_import_replace_values() {
    let app = app_with_typed_qso().await;
    let report = import(&app, "?mode=overwrite", FROM_SERVICE).await;
    assert_eq!(report.updated, 1);
    let (_, qso) = get_json(&app, "/api/v1/qsos/1").await;
    assert_eq!(qso["name"], "Service");
    assert_eq!(qso["rst_sent"], "57");
    assert_eq!(qso["callsign"], "G4ABC");
    assert_eq!(qso["time_on"], "12:34:00");
}

#[tokio::test]
async fn skip_leaves_matching_qsos_alone() {
    let app = app_with_typed_qso().await;
    let report = import(&app, "?mode=skip", FROM_SERVICE).await;
    assert_eq!((report.updated, report.skipped_duplicates), (0, 1));
    let (_, qso) = get_json(&app, "/api/v1/qsos/1").await;
    assert_eq!(qso["country"], Value::Null);
}

#[tokio::test]
async fn a_preview_reports_the_changes_but_makes_none() {
    let app = app_with_typed_qso().await;
    let report = import(&app, "?dry_run=true", FROM_SERVICE).await;
    assert!(report.dry_run);
    assert_eq!(report.updated, 1);
    assert!(report.field_updates.contains_key("country"));
    let (_, qso) = get_json(&app, "/api/v1/qsos/1").await;
    assert_eq!(qso["country"], Value::Null);

    // A preview of new QSOs adds nothing either.
    let fresh = new_app().await;
    let report = import(&fresh, "?dry_run=true", SAMPLE_ADIF).await;
    assert_eq!(report.imported, 2);
    let (_, list) = get_json(&fresh, "/api/v1/qsos").await;
    assert_eq!(list["total"], 0);
}

#[tokio::test]
async fn the_time_tolerance_decides_what_counts_as_the_same_qso() {
    let later = "<CALL:5>G4ABC<QSO_DATE:8>20260131<TIME_ON:4>1300<BAND:3>20m<MODE:3>FT8<EOR>";
    let app = app_with_typed_qso().await;
    let report = import(&app, "", later).await;
    assert_eq!(
        report.imported, 1,
        "26 minutes apart is a different QSO by default"
    );

    let app = app_with_typed_qso().await;
    let report = import(&app, "?time_tolerance_minutes=30", later).await;
    assert_eq!(report.imported, 0);
    assert_eq!(report.unchanged, 1);

    // A different band is a different QSO however close the time.
    let other_band = "<CALL:5>G4ABC<QSO_DATE:8>20260131<TIME_ON:4>1234<BAND:3>40m<MODE:3>FT8<EOR>";
    let app = app_with_typed_qso().await;
    assert_eq!(import(&app, "", other_band).await.imported, 1);
}

#[tokio::test]
async fn qsos_close_together_in_one_file_stay_separate_and_reimport_is_stable() {
    // Two contacts with the same station, mode and band a minute apart: both are real.
    let file = "<CALL:5>G4ABC<QSO_DATE:8>20260131<TIME_ON:6>123400<BAND:3>20m<MODE:3>FT8<NAME:3>One<EOR>\
                <CALL:5>G4ABC<QSO_DATE:8>20260131<TIME_ON:6>123500<BAND:3>20m<MODE:3>FT8<NAME:3>Two<EOR>";
    let app = new_app().await;
    let first = import(&app, "", file).await;
    assert_eq!((first.imported, first.updated), (2, 0), "{first:?}");

    for query in ["", "?mode=overwrite", "?mode=skip"] {
        let again = import(&app, query, file).await;
        assert_eq!(again.imported, 0, "{query}: {again:?}");
        assert_eq!(again.updated, 0, "{query}: {again:?}");
        assert_eq!(again.unchanged + again.skipped_duplicates, 2, "{query}");
    }
}

#[tokio::test]
async fn a_match_across_midnight_is_found() {
    let app = new_app().await;
    let mut late = valid_qso();
    late["time_on"] = json!("23:59:30");
    send_json(&app, "POST", "/api/v1/qsos", late).await;
    let next_day =
        "<CALL:5>G4ABC<QSO_DATE:8>20260201<TIME_ON:6>000030<BAND:3>20m<MODE:3>FT8<NAME:2>Al<EOR>";
    let report = import(&app, "", next_day).await;
    assert_eq!((report.imported, report.updated), (0, 1), "{report:?}");
}

#[tokio::test]
async fn invalid_import_options_are_rejected() {
    let app = new_app().await;
    for query in [
        "?mode=bogus",
        "?time_tolerance_minutes=61",
        "?time_tolerance_minutes=-1",
        "?dry_run=maybe",
    ] {
        let (status, _) = send(
            &app,
            "POST",
            &format!("/api/v1/adif/import{query}"),
            SAMPLE_ADIF,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
    }
}

#[tokio::test]
async fn a_qso_can_be_changed_by_sending_only_the_changed_fields() {
    let app = new_app().await;
    let mut qso = valid_qso();
    qso["name"] = json!("Old name");
    qso["comment"] = json!("keep me");
    let (_, created) = send_json(&app, "POST", "/api/v1/qsos", qso).await;
    let id = created["id"].as_i64().unwrap();
    let uri = format!("/api/v1/qsos/{id}");

    let (status, body) = send_json(
        &app,
        "PATCH",
        &uri,
        json!({"callsign": "g4xyz", "name": "New name", "rst_sent": "57", "comment": null}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["callsign"], "G4XYZ");
    assert_eq!(body["name"], "New name");
    assert_eq!(body["rst_sent"], "57");
    assert!(body["comment"].is_null(), "null clears a field");
    // Everything not mentioned is untouched.
    assert_eq!(body["mode"], "FT8");
    assert_eq!(body["band"], "20m");
    assert_eq!(body["qso_date"], created["qso_date"]);
    assert_eq!(body["created_at"], created["created_at"]);

    let (_, fetched) = get_json(&app, &uri).await;
    assert_eq!(fetched["callsign"], "G4XYZ");
}

#[tokio::test]
async fn an_invalid_change_is_refused_and_changes_nothing() {
    let app = new_app().await;
    let (_, created) = send_json(&app, "POST", "/api/v1/qsos", valid_qso()).await;
    let uri = format!("/api/v1/qsos/{}", created["id"]);

    let (status, body) = send_json(&app, "PATCH", &uri, json!({"callsign": null})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("callsign"));
    let (status, body) =
        send_json(&app, "PATCH", &uri, json!({"name": "ok", "freq": "fast"})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let (status, body) = send_json(&app, "PATCH", &uri, json!({"id": 99})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("unknown field"));
    let (status, _) = send(&app, "PATCH", &uri, "not json").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (_, fetched) = get_json(&app, &uri).await;
    assert_eq!(fetched["callsign"], "G4ABC");
    assert!(
        fetched["name"].is_null(),
        "the refused change left no trace"
    );

    let (status, _) = send_json(&app, "PATCH", "/api/v1/qsos/999", json!({"name": "x"})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_qso_can_be_deleted() {
    let app = new_app().await;
    let (_, a) = send_json(&app, "POST", "/api/v1/qsos", valid_qso()).await;
    let (_, b) = send_json(&app, "POST", "/api/v1/qsos", valid_qso()).await;
    let uri = format!("/api/v1/qsos/{}", a["id"]);

    let (status, _) = send(&app, "DELETE", &uri, Body::empty()).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = get_json(&app, &uri).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(&app, "DELETE", &uri, Body::empty()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (_, list) = get_json(&app, "/api/v1/qsos").await;
    assert_eq!(list["total"], 1);
    assert_eq!(list["items"][0]["id"], b["id"]);
}

#[tokio::test]
async fn the_log_can_be_filtered() {
    let app = new_app().await;
    for q in [
        json!({"callsign": "VP2MAA", "band": "40m", "mode": "FT8", "qso_date": "2026-12-04",
               "time_on": "10:51", "country": "Montserrat", "name": "Franco G.", "lotw_qsl_rcvd": "Y"}),
        json!({"callsign": "VK6WTF", "band": "40m", "mode": "FT8", "qso_date": "2026-12-04",
               "time_on": "10:30", "country": "Australia", "qth": "Perth"}),
        json!({"callsign": "VK5COL", "band": "15m", "mode": "MFSK", "submode": "FT4",
               "qso_date": "2026-12-04", "time_on": "01:41", "country": "Australia",
               "eqsl_qsl_rcvd": "Y"}),
        json!({"callsign": "JA1KDU", "band": "40m", "mode": "CW", "qso_date": "2026-11-21",
               "time_on": "09:01", "country": "Japan", "pota_ref": "JA-0001", "qsl_rcvd": "Y"}),
    ] {
        let (status, _) = send_json(&app, "POST", "/api/v1/qsos", q).await;
        assert_eq!(status, StatusCode::CREATED);
    }
    let calls = |body: &Value| -> Vec<String> {
        body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| q["callsign"].as_str().unwrap().to_owned())
            .collect()
    };
    let check = |query: &'static str, want: &'static [&'static str]| {
        let app = app.clone();
        async move {
            let (status, body) = get_json(&app, &format!("/api/v1/qsos?{query}")).await;
            assert_eq!(status, StatusCode::OK, "{query}: {body}");
            assert_eq!(calls(&body), want, "{query}");
            assert_eq!(body["total"], want.len(), "{query}");
            assert_eq!(body["log_total"], 4, "{query}");
        }
    };
    check("", &["VP2MAA", "VK6WTF", "VK5COL", "JA1KDU"]).await;
    check("call=vk", &["VK6WTF", "VK5COL"]).await;
    check("call=*W*", &["VK6WTF"]).await;
    check("band=40m", &["VP2MAA", "VK6WTF", "JA1KDU"]).await;
    check("band=15m,40M&mode=ft4", &["VK5COL"]).await;
    check("mode=FT8,CW", &["VP2MAA", "VK6WTF", "JA1KDU"]).await;
    check(
        "from=2026-12-01&to=2026-12-04",
        &["VP2MAA", "VK6WTF", "VK5COL"],
    )
    .await;
    check("country=austral", &["VK6WTF", "VK5COL"]).await;
    // eQSL doesn't count by default.
    check("confirmed=true", &["VP2MAA", "JA1KDU"]).await;
    check("confirmed=false", &["VK6WTF", "VK5COL"]).await;
    check("q=perth", &["VK6WTF"]).await;
    check("q=JA-0001", &["JA1KDU"]).await;
    check("q=100%25", &[]).await;
    let (status, body) = get_json(&app, "/api/v1/qsos?from=4/12/2026").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("from"), "{body}");
}

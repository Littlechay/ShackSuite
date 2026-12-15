//! HTTP API: routes, handlers, error mapping and the OpenAPI description.

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use shackcore::adif::ImportReport;
use shackcore::awards::{AwardSettings, Need, Tier, WatchEntry};
use shackcore::cluster::{
    ClusterCommand, ClusterLine, ClusterSettings, ClusterState, ClusterStatus, command,
};
use shackcore::dxcc::Entity;
use shackcore::geo::{Position, PositionSource};
use shackcore::merge::ImportMode;
use shackcore::qrz::{
    AutoLookupStatus, CallsignInfo, ConfirmationsStatus, CountryChange, CountryFixStatus,
    QrzAutomation, QrzJobsStatus, QrzSettings, QrzSettingsInput, QrzSyncReport, QrzSyncStatus,
    QrzTestResult, ServiceCheck, SyncFailure,
};
use shackcore::qso::{
    Count, LogSummary, LoggedStation, LoggedStationList, Qso, QsoBatch, QsoBatchResult, QsoChange,
    QsoData, QsoList,
};
use shackcore::spot::{Spot, SpotList, SpotStatus, Worked};
use shackcore::wsjtx::{
    Decode, Heard, ListenerState, QsoLoggedEvent, WsjtxCallRequest, WsjtxCallResult,
    WsjtxConfigureRequest, WsjtxHaltRequest, WsjtxLink, WsjtxSettings, WsjtxStatus,
};

use crate::dxcc::DxccStatus;
use shackcore::station::{StationSettings, StationSettingsInput};
use shackcore::validate::Strictness;
use shackcore::{API_PREFIX, ErrorResponse, HealthResponse};
use tower_http::cors::{AllowOrigin, CorsLayer};
use utoipa::{IntoParams, OpenApi};

use shackcore::pskreporter::{
    KEEP_MINUTES, PskLinkState, PskReport, PskReporterSettings, PskReporterStatus,
};

use shackcore::rig::{RigConnection, RigLink, RigModel, RigSettings, RigState, parse_freq};

use crate::AppState;
use crate::cluster::{SendError, resolve_target};
use crate::events::{ServerEvent, sse_stream};
use crate::qrz::LookupError;
use crate::spots::{self, SpotFilter};
use crate::store::{self, ImportError, ImportOptions, StationFilter};
use crate::wsjtx::CallError;

/// Largest ADIF file accepted for import.
const MAX_IMPORT_BYTES: usize = 64 * 1024 * 1024;
const DEFAULT_PAGE_SIZE: i64 = 100;
const MAX_PAGE_SIZE: i64 = 1000;

/// OpenAPI description of the server's API, served at `/api/v1/openapi.json`.
#[derive(OpenApi)]
#[openapi(
    paths(
        health,
        get_station,
        put_station,
        create_qso,
        list_qsos,
        summarise_qsos,
        batch_update_qsos,
        get_qso,
        update_qso,
        delete_qso,
        list_logged_stations,
        import_adif,
        export_adif,
        get_cluster_settings,
        put_cluster_settings,
        get_cluster_status,
        cluster_connect,
        cluster_disconnect,
        cluster_command,
        list_spots,
        get_dxcc_status,
        put_dxcc_cty,
        lookup_dxcc,
        get_award_map,
        get_award_progress,
        get_award_detail,
        get_solar,
        get_aurora,
        get_drap,
        get_ionosondes,
        get_muf_forecast,
        get_path_forecast,
        get_coverage_forecast,
        get_prop_paths,
        get_prop_settings,
        put_prop_settings,
        get_prop_status,
        get_prop_season,
        get_dxped_status,
        get_dxped_settings,
        put_dxped_settings,
        get_dxped_directory,
        get_dxped_activity,
        put_dxped_manual,
        delete_dxped_manual,
        refresh_dxped,
        check_station,
        get_wsjtx_settings,
        put_wsjtx_settings,
        get_wsjtx_status,
        get_wsjtx_decodes,
        call_in_wsjtx,
        halt_wsjtx,
        configure_wsjtx,
        get_qrz_settings,
        put_qrz_settings,
        test_qrz,
        lookup_callsign,
        get_qrz_sync,
        run_qrz_sync,
        retry_qrz_sync,
        get_qrz_jobs,
        put_qrz_automation,
        start_country_fix,
        cancel_country_fix,
        download_qrz_confirmations,
        get_pskreporter_settings,
        put_pskreporter_settings,
        get_pskreporter_status,
        list_psk_reports,
        get_rig_settings,
        put_rig_settings,
        get_award_settings,
        put_award_settings,
        get_lotw_settings,
        put_lotw_settings,
        get_lotw_status,
        test_lotw,
        download_lotw,
        upload_lotw,
        get_eqsl_settings,
        put_eqsl_settings,
        get_eqsl_status,
        test_eqsl,
        download_eqsl,
        upload_eqsl,
        retry_eqsl,
        get_iota_status,
        update_iota,
        load_iota,
        iota_suggestions,
        apply_iota,
        dismiss_iota,
        undismiss_iota,
        get_clublog_settings,
        put_clublog_settings,
        get_clublog_status,
        test_clublog,
        download_clublog,
        upload_clublog,
        retry_clublog,
        get_watchlist,
        put_watchlist,
        get_equipment,
        put_equipment,
        put_equipment_in_use,
        get_rig_state,
        list_rig_models,
        tune_rig,
        set_rig_mode,
        set_rig_ptt,
        set_rig_control,
        get_rig_caps,
        get_hamlib,
        list_hamlib_releases,
        install_hamlib,
        events
    ),
    components(schemas(
        AwardSettings,
        shackcore::history::AwardMap,
        shackcore::progress::AwardProgress,
        shackcore::progress::ProgressAward,
        shackcore::progress::ProgressItem,
        shackcore::progress::SlotCount,
        shackcore::progress::NewOne,
        shackcore::solar::SolarIndices,
        shackcore::aurora::AuroraMap,
        shackcore::drap::DrapMap,
        shackcore::ionosonde::IonosondeSet,
        shackcore::ionosonde::Ionosonde,
        shackcore::ionosphere::Grid,
        shackcore::ionosphere::predict::MufMap,
        shackcore::ionosphere::predict::PathForecast,
        shackcore::ionosphere::predict::PathOutlook,
        shackcore::ionosphere::predict::BandOutlook,
        shackcore::ionosphere::greyline::GreylineWindow,
        shackcore::ionosphere::greyline::GreylineEnd,
        shackcore::ionosphere::greyline::SunEvent,
        shackcore::ionosphere::predict::CoverageMap,
        shackcore::ionosphere::predict::LatLon,
        shackcore::ionosphere::predict::Layer,
        shackcore::ionosphere::predict::Mode,
        shackcore::solar::SmoothedSsn,
        shackcore::propagation::PropPath,
        shackcore::propagation::PathEnd,
        shackcore::propagation::PathSource,
        shackcore::propagation::PropSettings,
        shackcore::propagation::GlobalFeedStatus,
        shackcore::propagation::SeasonPoint,
        shackcore::dxped::Dxpedition,
        shackcore::dxped::DxpedState,
        shackcore::dxped::DxpedSettings,
        shackcore::dxped::DxpedStatus,
        shackcore::dxped::SourceStatus,
        shackcore::dxped::ManualEntry,
        shackcore::dxped::ActivityRow,
        shackcore::dxped::SightingSource,
        shackcore::dxped::ContinentReports,
        shackcore::dxped::NearestHearer,
        shackcore::dxped::BandForecast,
        shackcore::dxped::HourChance,
        shackcore::dxped::GreylineHint,
        crate::dxped::DxpedActivity,
        crate::dxped::QuietCall,
        shackcore::history::WorkedSet,
        shackcore::history::IslandMark,
        shackcore::history::StationHistory,
        shackcore::history::BandSlots,
        shackcore::history::SlotState,
        shackcore::history::PastQso,
        crate::dxcc::StationCheck,
        crate::dxcc::CheckedEntity,
        Need,
        Tier,
        WatchEntry,
        shackcore::equipment::Equipment,
        shackcore::equipment::Radio,
        shackcore::equipment::StationAntenna,
        shackcore::equipment::InUse,
        shackcore::equipment::QsoEquipment,
        shackcore::ionosphere::predict::End,
        shackcore::ionosphere::predict::PathKind,
        shackcore::ionosphere::antenna::Antenna,
        shackcore::ionosphere::antenna::AntennaModel,
        shackcore::ionosphere::antenna::Ground,
        shackcore::ionosphere::antenna::Radials,
        shackcore::ionosphere::antenna::Polarisation,
        shackcore::lotw::LotwSettings,
        shackcore::lotw::LotwSettingsInput,
        shackcore::lotw::LotwStatus,
        shackcore::lotw::LotwTestResult,
        shackcore::lotw::QslDownloadReport,
        shackcore::lotw::LotwUploadReport,
        shackcore::eqsl::EqslSettings,
        shackcore::eqsl::EqslSettingsInput,
        shackcore::eqsl::EqslStatus,
        shackcore::eqsl::EqslTestResult,
        shackcore::eqsl::EqslUploadReport,
        shackcore::iota::IotaStatus,
        shackcore::clublog::ClublogSettings,
        shackcore::clublog::ClublogSettingsInput,
        shackcore::clublog::ClublogStatus,
        shackcore::clublog::ClublogTestResult,
        shackcore::clublog::ClublogUploadReport,
        shackcore::iota::IotaSuggestion,
        shackcore::iota::IotaCandidate,
        shackcore::iota::IotaStrength,
        crate::iota::IotaFiles,
        crate::iota::IotaApply,
        crate::iota::IotaApplyItem,
        crate::iota::IotaDismiss,
        crate::iota::IotaChanged,
        shackcore::lotw::NewConfirmation,
        HealthResponse,
        ErrorResponse,
        StationSettings,
        StationSettingsInput,
        QsoData,
        Qso,
        QsoList,
        Count,
        LogSummary,
        QsoChange,
        QsoBatch,
        QsoBatchResult,
        LoggedStation,
        LoggedStationList,
        Position,
        PositionSource,
        ImportReport,
        ImportMode,
        ClusterSettings,
        ClusterStatus,
        ClusterState,
        ClusterCommand,
        ClusterLine,
        Spot,
        SpotList,
        Worked,
        SpotStatus,
        DxccStatus,
        Entity,
        WsjtxSettings,
        WsjtxLink,
        WsjtxStatus,
        ListenerState,
        Decode,
        Heard,
        WsjtxCallRequest,
        WsjtxHaltRequest,
        WsjtxConfigureRequest,
        WsjtxCallResult,
        QsoLoggedEvent,
        QrzSettings,
        QrzSettingsInput,
        QrzTestResult,
        ServiceCheck,
        CallsignInfo,
        QrzSyncStatus,
        QrzJobsStatus,
        QrzAutomation,
        CountryFixStatus,
        CountryChange,
        ConfirmationsStatus,
        AutoLookupStatus,
        QrzSyncReport,
        SyncFailure,
        PskReporterSettings,
        PskReporterStatus,
        PskLinkState,
        PskReport,
        RigSettings,
        RigConnection,
        RigState,
        RigLink,
        RigModel,
        TuneRequest,
        RigModeRequest,
        PttRequest,
        shackcore::rigcaps::RigCaps,
        shackcore::rigcaps::LevelSpec,
        shackcore::rigcaps::FreqRange,
        shackcore::rigcaps::RigFeatures,
        shackcore::rigcaps::Choice,
        shackcore::rigcaps::NumChoice,
        shackcore::rigcaps::ControlGroup,
        shackcore::rigcaps::FuncFeature,
        shackcore::rigcaps::LevelFeature,
        shackcore::rigcaps::SplitFeature,
        shackcore::rigcaps::OffsetFeature,
        shackcore::rigcaps::AntennaFeature,
        shackcore::rigcaps::FmFeature,
        shackcore::rigcaps::RigSetting,
        shackcore::rigcaps::ControlRequest,
        crate::hamlib::HamlibInfo,
        crate::hamlib::RigctldInfo,
        crate::hamlib::RigctldSource,
        crate::hamlib::HamlibRelease,
        crate::hamlib::HamlibAsset,
        HamlibInstallRequest
    )),
    info(
        title = "Shack Suite API",
        description = "API of the Shack Server, which owns the database and hardware connections."
    )
)]
pub struct ApiDoc;

/// An error returned to API clients as an [`ErrorResponse`].
#[derive(Debug)]
enum ApiError {
    BadRequest(String),
    NotFound(String),
    Forbidden(String),
    Conflict(String),
    Internal,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, error) = match self {
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            Self::NotFound(m) => (StatusCode::NOT_FOUND, m),
            Self::Forbidden(m) => (StatusCode::FORBIDDEN, m),
            Self::Conflict(m) => (StatusCode::CONFLICT, m),
            Self::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal server error".to_owned(),
            ),
        };
        (status, Json(ErrorResponse { error })).into_response()
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        if e.as_database_error()
            .is_some_and(|d| d.kind() == sqlx::error::ErrorKind::ForeignKeyViolation)
        {
            return Self::BadRequest(
                "a referenced record (such as contest_id) does not exist".into(),
            );
        }
        eprintln!("database error: {e}");
        Self::Internal
    }
}

/// Reports that the server is up.
#[utoipa::path(
    get,
    path = "/api/v1/health",
    responses((status = 200, description = "The server is up", body = HealthResponse))
)]
async fn health() -> Json<HealthResponse> {
    Json(HealthResponse::ok(env!("CARGO_PKG_VERSION")))
}

async fn openapi() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

/// Returns the station settings.
#[utoipa::path(
    get,
    path = "/api/v1/station",
    responses(
        (status = 200, description = "The station settings", body = StationSettings),
        (status = 404, description = "Settings have not been set yet", body = ErrorResponse)
    )
)]
async fn get_station(State(state): State<AppState>) -> Result<Json<StationSettings>, ApiError> {
    store::get_station(&state.db)
        .await?
        .map(Json)
        .ok_or_else(|| ApiError::NotFound("station settings have not been set".into()))
}

/// Creates or replaces the station settings.
#[utoipa::path(
    put,
    path = "/api/v1/station",
    request_body(content = StationSettingsInput, content_type = "application/json"),
    responses(
        (status = 200, description = "The stored settings", body = StationSettings),
        (status = 400, description = "Invalid settings", body = ErrorResponse)
    )
)]
async fn put_station(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Json<StationSettings>, ApiError> {
    let mut input = StationSettingsInput::from_json(&body).map_err(ApiError::BadRequest)?;
    input
        .normalise()
        .map_err(|errors| ApiError::BadRequest(errors.join("; ")))?;
    let saved = store::put_station(&state.db, &input).await?;
    // PSK Reporter follows the station callsign.
    state.pskreporter.station_changed();
    Ok(Json(saved))
}

/// Adds a QSO to the log.
#[utoipa::path(
    post,
    path = "/api/v1/qsos",
    request_body(content = QsoData, content_type = "application/json"),
    responses(
        (status = 201, description = "The stored QSO", body = Qso),
        (status = 400, description = "Invalid QSO", body = ErrorResponse)
    )
)]
async fn create_qso(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<(StatusCode, Json<Qso>), ApiError> {
    let mut data = QsoData::from_json(&body).map_err(ApiError::BadRequest)?;
    data.normalise(Strictness::Strict)
        .map_err(|errors| ApiError::BadRequest(errors.join("; ")))?;
    if data.source.is_none() {
        data.source = Some("manual".to_owned());
    }
    let mut conn = state.db.acquire().await?;
    let id = store::insert_qso(&mut conn, &data, None, None).await?;
    drop(conn);
    let qso = store::get_qso(&state.db, id)
        .await?
        .ok_or(ApiError::Internal)?;
    state.qrz.nudge();
    state.lotw.nudge();
    state.eqsl.nudge();
    state.clublog.nudge();
    Ok((StatusCode::CREATED, Json(qso)))
}

/// Paging and filter parameters for listing QSOs.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ListParams {
    /// Page size, 1 to 1000 (default 100).
    limit: Option<i64>,
    /// Number of QSOs to skip (default 0).
    offset: Option<i64>,
    /// A callsign, or a pattern with `*` and `?`; without wildcards it matches the start.
    call: Option<String>,
    /// Comma-separated bands, such as `20m,40m`.
    band: Option<String>,
    /// Comma-separated modes, matched against the mode or the submode.
    mode: Option<String>,
    /// Only QSOs on or after this date, `YYYY-MM-DD`.
    from: Option<String>,
    /// Only QSOs on or before this date, `YYYY-MM-DD`.
    to: Option<String>,
    /// Text the country contains.
    country: Option<String>,
    /// `true` for confirmed QSOs only, `false` for unconfirmed ones only. "Confirmed" uses the
    /// sources chosen in the award settings.
    confirmed: Option<bool>,
    /// Text to find in the callsign, name, QTH, grid, state, comment, notes or a reference.
    q: Option<String>,
    /// Comma-separated confirmation conditions, all of which must hold, each
    /// `service:state`: services `card`, `lotw`, `eqsl`, `qrz`; states `not_sent`, `sent`,
    /// `to_send` (requested or queued), `rcvd`, `not_rcvd`, `requested` (asked for, not come),
    /// `not_asked` (not confirmed and not asked for).
    qsl: Option<String>,
    /// `entity`: only QSOs whose DXCC entity isn't confirmed yet; `band`: only those whose
    /// entity isn't confirmed on their band yet. Confirmed by the sources that count.
    need: Option<String>,
    /// Comma-separated sources that count as a confirmation for `confirmed` (`lotw`, `card`,
    /// `eqsl`, `qrz`). Default: those chosen in the award settings.
    confirm_by: Option<String>,
    /// Order: `date` (default), `call`, `band`, `mode`, `country`, `freq`, `name` or `grid`.
    sort: Option<String>,
    /// `desc` (default) or `asc`.
    dir: Option<String>,
}

/// Reads the filter part of the list parameters, and the SQL for "confirmed" it implies.
async fn qso_filter(
    state: &AppState,
    params: &ListParams,
) -> Result<(store::QsoFilter, String), ApiError> {
    let qsl = list_param(&params.qsl)
        .iter()
        .map(|c| store::QslCondition::parse(c))
        .collect::<Result<Vec<_>, _>>()
        .map_err(ApiError::BadRequest)?;
    let filter = store::QsoFilter {
        call: text_param(&params.call),
        bands: list_param(&params.band),
        modes: list_param(&params.mode),
        from: date_param(&params.from, "from")?,
        to: date_param(&params.to, "to")?,
        country: text_param(&params.country),
        confirmed: params.confirmed,
        text: text_param(&params.q),
        qsl,
        need: match params.need.as_deref().map(str::trim) {
            None | Some("") => None,
            Some("entity" | "dxcc") => Some(store::Need::Entity),
            Some("band") => Some(store::Need::Band),
            Some(other) => {
                return Err(ApiError::BadRequest(format!(
                    "need should be entity or band, not {other:?}"
                )));
            }
        },
    };
    let sources = match &params.confirm_by {
        None => state.dxcc.settings().await?.confirm,
        Some(_) => {
            let mut c = shackcore::awards::ConfirmSources {
                lotw: false,
                card: false,
                eqsl: false,
                qrz: false,
                clublog: false,
            };
            for s in list_param(&params.confirm_by) {
                match s.to_ascii_lowercase().as_str() {
                    "lotw" => c.lotw = true,
                    "card" | "qsl" => c.card = true,
                    "eqsl" => c.eqsl = true,
                    "qrz" => c.qrz = true,
                    "clublog" => c.clublog = true,
                    other => {
                        return Err(ApiError::BadRequest(format!(
                            "unknown confirmation source {other:?}"
                        )));
                    }
                }
            }
            c
        }
    };
    Ok((filter, crate::dxcc::confirmed_sql(&sources)))
}

/// A non-empty, trimmed text parameter.
fn text_param(v: &Option<String>) -> Option<String> {
    v.as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

/// A comma-separated list parameter.
fn list_param(v: &Option<String>) -> Vec<String> {
    v.as_deref()
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A date parameter, which must be `YYYY-MM-DD`.
fn date_param(v: &Option<String>, name: &str) -> Result<Option<String>, ApiError> {
    match text_param(v) {
        None => Ok(None),
        Some(d) => {
            let ok = d.len() == 10
                && d.chars().enumerate().all(|(i, c)| {
                    if i == 4 || i == 7 {
                        c == '-'
                    } else {
                        c.is_ascii_digit()
                    }
                });
            if ok {
                Ok(Some(d))
            } else {
                Err(ApiError::BadRequest(format!(
                    "{name} must be a date like 2026-12-04"
                )))
            }
        }
    }
}

/// Lists QSOs, newest first, optionally filtered.
#[utoipa::path(
    get,
    path = "/api/v1/qsos",
    params(ListParams),
    responses(
        (status = 200, description = "A page of QSOs", body = QsoList),
        (status = 400, description = "A bad date", body = ErrorResponse)
    )
)]
async fn list_qsos(
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Result<Json<QsoList>, ApiError> {
    let limit = params
        .limit
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    let offset = params.offset.unwrap_or(0).max(0);
    let (filter, confirmed) = qso_filter(&state, &params).await?;
    let sort = store::QsoSort::parse(params.sort.as_deref().unwrap_or(""))
        .map_err(ApiError::BadRequest)?;
    let descending = !params
        .dir
        .as_deref()
        .is_some_and(|d| d.eq_ignore_ascii_case("asc"));
    let (total, log_total, items) = store::list_qsos_sorted(
        &state.db, &filter, &confirmed, sort, descending, limit, offset,
    )
    .await?;
    Ok(Json(QsoList {
        total,
        log_total,
        limit,
        offset,
        items,
    }))
}

/// Totals for the QSOs the filter selects (the same filter parameters as listing QSOs; paging
/// and order are ignored): QSOs, callsigns, countries, confirmations, days, and counts per
/// band, mode and day.
#[utoipa::path(
    get,
    path = "/api/v1/qsos/summary",
    params(ListParams),
    responses(
        (status = 200, description = "Totals", body = LogSummary),
        (status = 400, description = "A bad filter", body = ErrorResponse)
    )
)]
async fn summarise_qsos(
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Result<Json<LogSummary>, ApiError> {
    let (filter, confirmed) = qso_filter(&state, &params).await?;
    Ok(Json(
        store::summarise_qsos(&state.db, &filter, &confirmed).await?,
    ))
}

/// Changes confirmation fields of many QSOs at once (marking cards sent, LoTW confirmations
/// received and so on). All the changes are made or none. The reply gives the changed fields
/// as they were, so sending `previous` back as a batch undoes it.
#[utoipa::path(
    post,
    path = "/api/v1/qsos/batch",
    request_body = QsoBatch,
    responses(
        (status = 200, description = "What changed, and how to undo it", body = QsoBatchResult),
        (status = 400, description = "A change that isn't allowed or valid", body = ErrorResponse)
    )
)]
async fn batch_update_qsos(
    State(state): State<AppState>,
    Json(batch): Json<QsoBatch>,
) -> Result<Json<QsoBatchResult>, ApiError> {
    if batch.items.len() > 20_000 {
        return Err(ApiError::BadRequest("at most 20000 QSOs at once".into()));
    }
    let (updated, previous) =
        store::apply_batch(&state.db, &batch.items)
            .await
            .map_err(|e| match e {
                store::BatchError::Invalid(m) => ApiError::BadRequest(m),
                store::BatchError::Db(e) => e.into(),
            })?;
    if updated > 0 {
        state.events.publish(ServerEvent::LogChanged);
    }
    Ok(Json(QsoBatchResult { updated, previous }))
}

/// Returns one QSO.
#[utoipa::path(
    get,
    path = "/api/v1/qsos/{id}",
    params(("id" = i64, Path, description = "QSO id")),
    responses(
        (status = 200, description = "The QSO", body = Qso),
        (status = 404, description = "No such QSO", body = ErrorResponse)
    )
)]
async fn get_qso(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Qso>, ApiError> {
    store::get_qso(&state.db, id)
        .await?
        .map(Json)
        .ok_or_else(|| ApiError::NotFound(format!("no QSO with id {id}")))
}

/// Changes some fields of a QSO. The body is a JSON object holding only the fields to change;
/// a field set to `null` is cleared. The result must still be a valid QSO (callsign, mode, date,
/// time and band or frequency are required), otherwise nothing is changed.
#[utoipa::path(
    patch,
    path = "/api/v1/qsos/{id}",
    params(("id" = i64, Path, description = "QSO id")),
    request_body(content = QsoData, content_type = "application/json", description = "The fields to change"),
    responses(
        (status = 200, description = "The updated QSO", body = Qso),
        (status = 400, description = "Invalid change", body = ErrorResponse),
        (status = 404, description = "No such QSO", body = ErrorResponse)
    )
)]
async fn update_qso(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    body: Bytes,
) -> Result<Json<Qso>, ApiError> {
    let patch: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&body)
        .map_err(|e| ApiError::BadRequest(format!("body must be a JSON object: {e}")))?;
    let existing = store::get_qso(&state.db, id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("no QSO with id {id}")))?;
    let known = QsoData::field_names();
    if let Some(unknown) = patch.keys().find(|k| !known.contains(k)) {
        return Err(ApiError::BadRequest(format!("unknown field: {unknown}")));
    }
    let serde_json::Value::Object(mut merged) =
        serde_json::to_value(&existing.data).map_err(|_| ApiError::Internal)?
    else {
        return Err(ApiError::Internal);
    };
    let fields: Vec<String> = patch.keys().cloned().collect();
    merged.extend(patch);
    let bytes = serde_json::to_vec(&merged).map_err(|_| ApiError::Internal)?;
    let mut data = QsoData::from_json(&bytes).map_err(ApiError::BadRequest)?;
    data.normalise(Strictness::Strict)
        .map_err(|errors| ApiError::BadRequest(errors.join("; ")))?;
    store::update_qso(&state.db, id, &data, &fields).await?;
    state.qrz.nudge();
    store::get_qso(&state.db, id)
        .await?
        .map(Json)
        .ok_or_else(|| ApiError::NotFound(format!("no QSO with id {id}")))
}

/// Deletes a QSO from the log.
#[utoipa::path(
    delete,
    path = "/api/v1/qsos/{id}",
    params(("id" = i64, Path, description = "QSO id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "No such QSO", body = ErrorResponse)
    )
)]
async fn delete_qso(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if store::delete_qso(&state.db, id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound(format!("no QSO with id {id}")))
    }
}

/// Options for an ADIF import.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ImportParams {
    /// What to do with QSOs already in the log: `skip`, `merge` (the default) or `overwrite`.
    mode: Option<ImportMode>,
    /// If true, report what would happen but change nothing.
    dry_run: Option<bool>,
    /// How many minutes apart two start times may be for the QSOs to count as the same
    /// (0 to 60, default 5).
    time_tolerance_minutes: Option<i64>,
}

/// Imports an ADIF file.
///
/// A QSO in the file is matched to one already in the log by callsign, mode, band and start
/// time (within the tolerance). With `mode=merge` (the default) a match gains any information
/// it lacked and has its confirmations updated, without losing anything already there. With
/// `overwrite` the imported values replace existing ones, except the QSO's callsign, date,
/// time and mode. With `skip` matches are left alone. QSOs with no match are added. The
/// response says what was added, updated and kept; with `dry_run` nothing is changed.
#[utoipa::path(
    post,
    path = "/api/v1/adif/import",
    params(ImportParams),
    request_body(content = String, content_type = "text/plain", description = "The contents of an .adi file"),
    responses(
        (status = 200, description = "Import summary", body = ImportReport),
        (status = 400, description = "The file is not valid ADIF, or an option is invalid", body = ErrorResponse)
    )
)]
async fn import_adif(
    State(state): State<AppState>,
    Query(params): Query<ImportParams>,
    body: Bytes,
) -> Result<Json<ImportReport>, ApiError> {
    let defaults = ImportOptions::default();
    let tolerance = params
        .time_tolerance_minutes
        .unwrap_or(defaults.time_tolerance_minutes);
    if !(0..=60).contains(&tolerance) {
        return Err(ApiError::BadRequest(
            "time_tolerance_minutes must be between 0 and 60".into(),
        ));
    }
    let options = ImportOptions {
        mode: params.mode.unwrap_or(defaults.mode),
        dry_run: params.dry_run.unwrap_or(false),
        time_tolerance_minutes: tolerance,
    };
    match store::import_adif(&state.db, &body, options).await {
        Ok(report) => {
            if !report.dry_run && report.imported + report.updated > 0 {
                state.qrz.nudge();
            }
            Ok(Json(report))
        }
        Err(ImportError::Parse(message)) => Err(ApiError::BadRequest(format!(
            "not a valid ADIF file: {message}"
        ))),
        Err(ImportError::Db(e)) => Err(e.into()),
    }
}

/// Exports the whole log as an ADIF file.
#[utoipa::path(
    get,
    path = "/api/v1/adif/export",
    responses((status = 200, description = "The log as ADIF", body = String, content_type = "text/plain"))
)]
async fn export_adif(State(state): State<AppState>) -> Result<Response, ApiError> {
    let text = store::export_adif(&state.db).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"shack-suite.adi\"",
            ),
        ],
        text,
    )
        .into_response())
}

/// Whether a browser `Origin` may use the API.
///
/// The server binds to localhost, but any web page the user visits could still make their
/// browser call it. Only the Shack Suite desktop clients (Tauri's webview origins) and the
/// development server of the client UI are allowed. Requests with no `Origin` header (curl,
/// native clients) are unaffected. Phase 2 will replace this with real authentication.
fn origin_allowed(origin: &str) -> bool {
    matches!(
        origin,
        "tauri://localhost"
            | "http://tauri.localhost"
            | "https://tauri.localhost"
            | "http://localhost:1420"
            | "http://127.0.0.1:1420"
    )
}

/// Rejects browser requests from origins that aren't allowed, before any handler runs. This
/// matters for "simple" cross-site POSTs, which browsers send without a CORS preflight.
async fn check_origin(request: Request, next: Next) -> Response {
    let allowed = request
        .headers()
        .get(header::ORIGIN)
        .is_none_or(|v| v.to_str().is_ok_and(origin_allowed));
    if allowed {
        next.run(request).await
    } else {
        ApiError::Forbidden("this origin is not allowed to use the API".into()).into_response()
    }
}

/// Returns the cluster connection settings.
#[utoipa::path(
    get,
    path = "/api/v1/cluster/settings",
    responses((status = 200, description = "The settings", body = ClusterSettings))
)]
async fn get_cluster_settings(
    State(state): State<AppState>,
) -> Result<Json<ClusterSettings>, ApiError> {
    Ok(Json(spots::get_cluster_settings(&state.db).await?))
}

/// Replaces the cluster connection settings. They apply the next time a connection is made.
#[utoipa::path(
    put,
    path = "/api/v1/cluster/settings",
    request_body(content = ClusterSettings, content_type = "application/json"),
    responses(
        (status = 200, description = "The stored settings", body = ClusterSettings),
        (status = 400, description = "Invalid settings", body = ErrorResponse)
    )
)]
async fn put_cluster_settings(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Json<ClusterSettings>, ApiError> {
    let settings: ClusterSettings = serde_json::from_slice(&body)
        .map_err(|e| ApiError::BadRequest(format!("invalid JSON: {e}")))?;
    let settings = settings
        .validated()
        .map_err(|errors| ApiError::BadRequest(errors.join("; ")))?;
    spots::put_cluster_settings(&state.db, &settings).await?;
    Ok(Json(settings))
}

/// Reports the state of the cluster connection.
#[utoipa::path(
    get,
    path = "/api/v1/cluster/status",
    responses((status = 200, description = "The connection state", body = ClusterStatus))
)]
async fn get_cluster_status(State(state): State<AppState>) -> Json<ClusterStatus> {
    Json(state.cluster.status())
}

/// Connects to the configured cluster node (switching if already connected). Returns at once;
/// follow progress with the status or the event stream.
#[utoipa::path(
    post,
    path = "/api/v1/cluster/connect",
    responses(
        (status = 200, description = "Connecting", body = ClusterStatus),
        (status = 400, description = "No node or callsign configured", body = ErrorResponse)
    )
)]
async fn cluster_connect(State(state): State<AppState>) -> Result<Json<ClusterStatus>, ApiError> {
    let target = resolve_target(&state.db).await.map_err(|e| match e {
        crate::cluster::TargetError::Db(m) => {
            eprintln!("database error: {m}");
            ApiError::Internal
        }
        other => ApiError::BadRequest(other.message()),
    })?;
    state.cluster.connect(target).await;
    Ok(Json(state.cluster.status()))
}

/// Disconnects from the cluster node and stops any reconnection attempts.
#[utoipa::path(
    post,
    path = "/api/v1/cluster/disconnect",
    responses((status = 200, description = "Disconnecting", body = ClusterStatus))
)]
async fn cluster_disconnect(State(state): State<AppState>) -> Json<ClusterStatus> {
    state.cluster.disconnect().await;
    Json(state.cluster.status())
}

/// Sends a command (such as `sh/dx 10`) to the node. Its reply arrives on the event stream.
#[utoipa::path(
    post,
    path = "/api/v1/cluster/command",
    request_body(content = ClusterCommand, content_type = "application/json"),
    responses(
        (status = 204, description = "Sent"),
        (status = 400, description = "Invalid command", body = ErrorResponse),
        (status = 409, description = "Not connected", body = ErrorResponse)
    )
)]
async fn cluster_command(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<StatusCode, ApiError> {
    let request: ClusterCommand = serde_json::from_slice(&body)
        .map_err(|e| ApiError::BadRequest(format!("invalid JSON: {e}")))?;
    let line =
        command(&request.command).map_err(|e| ApiError::BadRequest(format!("command: {e}")))?;
    state
        .cluster
        .send(line)
        .await
        .map_err(|SendError::NotConnected| {
            ApiError::Conflict("not connected to a cluster node".into())
        })?;
    Ok(StatusCode::NO_CONTENT)
}

/// Filters for listing spots.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct SpotParams {
    /// Page size, 1 to 1000 (default 200).
    limit: Option<i64>,
    /// Comma-separated bands, for instance `20m,40m`.
    band: Option<String>,
    /// Comma-separated modes, for instance `FT8,CW`.
    mode: Option<String>,
    /// A callsign or pattern (`VP8*`, `G4?BC`); without wildcards it matches the start.
    call: Option<String>,
    /// Only spots from the last this-many minutes (1 to 10080).
    max_age_minutes: Option<i64>,
}

fn split_list(
    value: Option<&str>,
    normalise: fn(&str) -> Result<String, String>,
    name: &str,
) -> Result<Vec<String>, ApiError> {
    value
        .into_iter()
        .flat_map(|v| v.split(','))
        .filter(|v| !v.trim().is_empty())
        .map(|v| normalise(v).map_err(|e| ApiError::BadRequest(format!("{name}: {e}"))))
        .collect()
}

/// Lists recent DX spots, newest first, each marked with whether the log already holds the
/// station (on any band, on this band, on this band and mode).
#[utoipa::path(
    get,
    path = "/api/v1/spots",
    params(SpotParams),
    responses(
        (status = 200, description = "Spots", body = SpotList),
        (status = 400, description = "Invalid filter", body = ErrorResponse)
    )
)]
async fn list_spots(
    State(state): State<AppState>,
    Query(params): Query<SpotParams>,
) -> Result<Json<SpotList>, ApiError> {
    let limit = params.limit.unwrap_or(200);
    if !(1..=MAX_PAGE_SIZE).contains(&limit) {
        return Err(ApiError::BadRequest(format!(
            "limit: must be between 1 and {MAX_PAGE_SIZE}"
        )));
    }
    if params
        .max_age_minutes
        .is_some_and(|m| !(1..=10080).contains(&m))
    {
        return Err(ApiError::BadRequest(
            "max_age_minutes: must be between 1 and 10080".into(),
        ));
    }
    if params.call.as_deref().is_some_and(|c| {
        c.len() > 20
            || !c
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '/' | '*' | '?'))
    }) {
        return Err(ApiError::BadRequest(
            "call: letters, digits, '/', '*' and '?' only, up to 20 characters".into(),
        ));
    }
    let filter = SpotFilter {
        bands: split_list(params.band.as_deref(), shackcore::validate::band, "band")?,
        modes: split_list(params.mode.as_deref(), shackcore::validate::mode, "mode")?,
        call: params.call,
        max_age_minutes: params.max_age_minutes,
        limit,
    };
    let mut spots = spots::list_spots(&state.db, &filter).await?;
    state.dxcc.annotate(&mut spots).await?;
    Ok(Json(SpotList { spots }))
}

/// Filters for listing the stations in the log.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct LoggedStationParams {
    /// Most stations returned, 1 to 20000 (default 5000).
    limit: Option<i64>,
    /// Only QSOs on these bands, comma-separated, for instance `20m,40m`.
    band: Option<String>,
    /// Only QSOs in these modes, comma-separated, for instance `FT8,CW`.
    mode: Option<String>,
}

/// The stations in the log, one per callsign, most recently worked first, each with where it
/// is (from its locator, or else the middle of its DXCC entity once `cty.dat` is loaded).
/// Meant for plotting the log on a map.
#[utoipa::path(
    get,
    path = "/api/v1/log/stations",
    params(LoggedStationParams),
    responses(
        (status = 200, description = "Stations in the log", body = LoggedStationList),
        (status = 400, description = "Invalid filter", body = ErrorResponse)
    )
)]
async fn list_logged_stations(
    State(state): State<AppState>,
    Query(params): Query<LoggedStationParams>,
) -> Result<Json<LoggedStationList>, ApiError> {
    let limit = params.limit.unwrap_or(5000);
    if !(1..=20_000).contains(&limit) {
        return Err(ApiError::BadRequest(
            "limit: must be between 1 and 20000".into(),
        ));
    }
    let filter = StationFilter {
        bands: split_list(params.band.as_deref(), shackcore::validate::band, "band")?,
        modes: split_list(params.mode.as_deref(), shackcore::validate::mode, "mode")?,
        limit,
    };
    let (total, mut stations) = store::list_logged_stations(&state.db, &filter).await?;
    state.dxcc.locate_stations(&mut stations).await?;
    Ok(Json(LoggedStationList { total, stations }))
}

/// Size limit for a `cty.dat` upload (Big CTY is about 1 MB).
const MAX_CTY_BYTES: usize = 8 * 1024 * 1024;

/// Whether DXCC data (a Country Files `cty.dat`) has been loaded.
#[utoipa::path(
    get,
    path = "/api/v1/dxcc",
    responses((status = 200, description = "DXCC data status", body = DxccStatus))
)]
async fn get_dxcc_status(State(state): State<AppState>) -> Result<Json<DxccStatus>, ApiError> {
    Ok(Json(state.dxcc.status().await?))
}

/// Loads (or replaces) the DXCC data from the text of a Country Files `cty.dat`. With it, spots
/// carry their country and an ATNO status. Big CTY is available from country-files.com.
#[utoipa::path(
    put,
    path = "/api/v1/dxcc/cty",
    request_body(content = String, content_type = "text/plain", description = "The contents of cty.dat"),
    responses(
        (status = 200, description = "Loaded", body = DxccStatus),
        (status = 400, description = "Not a cty.dat file", body = ErrorResponse)
    )
)]
async fn put_dxcc_cty(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Json<DxccStatus>, ApiError> {
    let text = String::from_utf8_lossy(&body);
    match state.dxcc.load(&text).await? {
        Ok(status) => Ok(Json(status)),
        Err(message) => Err(ApiError::BadRequest(format!(
            "not a cty.dat file: {message}"
        ))),
    }
}

/// Parameters for a DXCC lookup.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct LookupParams {
    /// The callsign to look up.
    call: String,
}

/// Finds the DXCC entity of a callsign.
#[utoipa::path(
    get,
    path = "/api/v1/dxcc/lookup",
    params(LookupParams),
    responses(
        (status = 200, description = "The entity", body = Entity),
        (status = 404, description = "No DXCC data loaded, or the callsign matches no entity", body = ErrorResponse)
    )
)]
async fn lookup_dxcc(
    State(state): State<AppState>,
    Query(params): Query<LookupParams>,
) -> Result<Json<Entity>, ApiError> {
    let table = state
        .dxcc
        .table()
        .await?
        .ok_or_else(|| ApiError::NotFound("no DXCC data is loaded".into()))?;
    table
        .lookup(&params.call)
        .cloned()
        .map(Json)
        .ok_or_else(|| ApiError::NotFound("no entity matches that callsign".into()))
}

/// The latest sun and geomagnetic indices from NOAA SWPC. The first request starts the
/// server fetching them (every 15 minutes); until the first fetch they are all empty.
#[utoipa::path(
    get,
    path = "/api/v1/solar",
    responses((status = 200, description = "The latest indices", body = shackcore::solar::SolarIndices))
)]
async fn get_solar(State(state): State<AppState>) -> Json<shackcore::solar::SolarIndices> {
    Json(state.solar.latest())
}

/// The latest aurora forecast from NOAA SWPC's OVATION model: the chance of aurora overhead
/// in each one-degree cell where it is at least 3 %. The first request starts the server
/// fetching it (every 10 minutes); until the first fetch it has no cells.
#[utoipa::path(
    get,
    path = "/api/v1/aurora",
    responses((status = 200, description = "The latest forecast", body = shackcore::aurora::AuroraMap))
)]
async fn get_aurora(State(state): State<AppState>) -> Json<shackcore::aurora::AuroraMap> {
    Json((*state.aurora.latest()).clone())
}

/// The latest D-region absorption map from NOAA SWPC (D-RAP): the highest frequency losing
/// 1 dB to absorption, every 2° of latitude and 4° of longitude. The first request starts
/// the server fetching it (every 5 minutes); until then it has no grid.
#[utoipa::path(
    get,
    path = "/api/v1/drap",
    responses((status = 200, description = "The latest map", body = shackcore::drap::DrapMap))
)]
async fn get_drap(State(state): State<AppState>) -> Json<shackcore::drap::DrapMap> {
    Json((*state.drap.latest()).clone())
}

/// The latest reading from each ionosonde: foF2 and the MUF for 3000 km, gathered by the
/// GIRO network (through KC2G's propagation site). The first request starts the server
/// fetching them (every 10 minutes).
#[utoipa::path(
    get,
    path = "/api/v1/ionosondes",
    responses((status = 200, description = "The latest readings", body = shackcore::ionosonde::IonosondeSet))
)]
async fn get_ionosondes(State(state): State<AppState>) -> Json<shackcore::ionosonde::IonosondeSet> {
    Json((*state.ionosondes.latest()).clone())
}

/// How far ahead to forecast.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct AheadParams {
    /// Hours ahead of now (0 to 24, default 0).
    hours: Option<u32>,
}

/// The MUF for a 3000 km hop around the world, from the built-in model corrected by the
/// latest ionosonde readings (which count for less the further ahead the forecast is).
#[utoipa::path(
    get,
    path = "/api/v1/forecast/muf",
    params(AheadParams),
    responses((status = 200, description = "The map", body = shackcore::ionosphere::predict::MufMap))
)]
async fn get_muf_forecast(
    State(state): State<AppState>,
    Query(p): Query<AheadParams>,
) -> Json<shackcore::ionosphere::predict::MufMap> {
    Json((*state.forecast.muf(p.hours.unwrap_or(0)).await).clone())
}

fn place(
    lat: Option<f64>,
    lon: Option<f64>,
    what: &str,
) -> Result<Option<shackcore::ionosphere::predict::LatLon>, ApiError> {
    match (lat, lon) {
        (None, None) => Ok(None),
        (Some(lat), Some(lon))
            if (-90.0..=90.0).contains(&lat) && (-180.0..=360.0).contains(&lon) =>
        {
            Ok(Some(shackcore::ionosphere::predict::LatLon { lat, lon }))
        }
        _ => Err(ApiError::BadRequest(format!(
            "{what} needs a latitude (−90 to 90) and a longitude"
        ))),
    }
}

fn forecast_mode(mode: Option<&str>) -> Result<shackcore::ionosphere::predict::Mode, ApiError> {
    mode.map_or(Ok(shackcore::ionosphere::predict::Mode::default()), |m| {
        shackcore::ionosphere::predict::Mode::parse(m)
            .ok_or_else(|| ApiError::BadRequest(format!("unknown mode {m:?}: use ssb, cw or ft8")))
    })
}

impl From<crate::forecast::ForecastError> for ApiError {
    fn from(e: crate::forecast::ForecastError) -> Self {
        match e {
            crate::forecast::ForecastError::NoStation => ApiError::NotFound(
                "the station's grid square is not set, so there is nowhere to forecast from".into(),
            ),
            crate::forecast::ForecastError::Database(e) => e.into(),
        }
    }
}

/// Which path to forecast.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct PathForecastParams {
    /// Where to (degrees).
    lat: f64,
    lon: f64,
    /// Where from (degrees); the station's grid square when absent.
    from_lat: Option<f64>,
    from_lon: Option<f64>,
    /// `ssb` (the default), `cw` or `ft8`.
    mode: Option<String>,
    /// The UTC day (`2026-12-07`); today when absent.
    date: Option<String>,
}

/// A path's prospects through a UTC day, hour by hour, and now: the MUF, the LUF and the
/// chance of a usable signal on each band, from the built-in model for a 100 W station, and
/// the greyline windows in the next 24 hours (or through the day asked for).
#[utoipa::path(
    get,
    path = "/api/v1/forecast/path",
    params(PathForecastParams),
    responses(
        (status = 200, description = "The forecast", body = shackcore::ionosphere::predict::PathForecast),
        (status = 400, description = "Bad place, mode or date", body = ErrorResponse),
        (status = 404, description = "No starting place given and no station grid square", body = ErrorResponse)
    )
)]
async fn get_path_forecast(
    State(state): State<AppState>,
    Query(p): Query<PathForecastParams>,
) -> Result<Json<shackcore::ionosphere::predict::PathForecast>, ApiError> {
    let to = place(Some(p.lat), Some(p.lon), "the place")?.expect("both given");
    let from = place(p.from_lat, p.from_lon, "the starting place")?;
    let mode = forecast_mode(p.mode.as_deref())?;
    let day = match p.date.as_deref() {
        None | Some("") => None,
        Some(d) => Some(
            shackcore::ionosonde::unix_from_iso(&format!("{d}T00:00:00"))
                .ok_or_else(|| ApiError::BadRequest(format!("{d:?} is not a date (2026-12-07)")))?,
        ),
    };
    Ok(Json(state.forecast.path(from, to, mode, day).await?))
}

/// Which coverage map.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct CoverageParams {
    /// The band (`20m`).
    band: String,
    /// `ssb` (the default), `cw` or `ft8`.
    mode: Option<String>,
    /// Hours ahead of now (0 to 24, default 0).
    hours: Option<u32>,
    /// Where from (degrees); the station's grid square when absent.
    from_lat: Option<f64>,
    from_lon: Option<f64>,
}

/// The chance of a usable signal on one band from the station (or another place) to
/// everywhere, every 2° of latitude and 4° of longitude, from the built-in model.
#[utoipa::path(
    get,
    path = "/api/v1/forecast/coverage",
    params(CoverageParams),
    responses(
        (status = 200, description = "The map", body = shackcore::ionosphere::predict::CoverageMap),
        (status = 400, description = "Unknown band or mode", body = ErrorResponse),
        (status = 404, description = "No starting place given and no station grid square", body = ErrorResponse)
    )
)]
async fn get_coverage_forecast(
    State(state): State<AppState>,
    Query(p): Query<CoverageParams>,
) -> Result<Json<shackcore::ionosphere::predict::CoverageMap>, ApiError> {
    let band = p.band.trim().to_ascii_lowercase();
    let mhz = shackcore::ionosphere::predict::band_mhz(&band)
        .ok_or_else(|| ApiError::BadRequest(format!("no forecast for the {band} band")))?;
    let from = place(p.from_lat, p.from_lon, "the starting place")?;
    let mode = forecast_mode(p.mode.as_deref())?;
    let map = state
        .forecast
        .coverage(from, &band, mhz, mode, p.hours.unwrap_or(0))
        .await?;
    Ok(Json((*map).clone()))
}

/// Which propagation paths to give.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct PathParams {
    /// Comma-separated bands (`20m,40m`); all when absent.
    bands: Option<String>,
    /// How far back, in minutes (1 to 180, default 30).
    minutes: Option<u32>,
    /// Comma-separated sources (`cluster`, `wsjtx`, `pskreporter`); all when absent.
    sources: Option<String>,
    /// The most paths to give, newest first (default 8000, at most 20000).
    limit: Option<usize>,
}

fn list(text: Option<&str>) -> Vec<String> {
    text.unwrap_or("")
        .split(',')
        .map(|b| b.trim().to_ascii_lowercase())
        .filter(|b| !b.is_empty())
        .collect()
}

/// Paths heard recently: who heard whom, on which band, the best signal and how long ago,
/// from cluster spots, WSJT-X decodes and PSK Reporter. Grouped by band, source and the
/// four-character squares at each end.
#[utoipa::path(
    get,
    path = "/api/v1/prop/paths",
    params(PathParams),
    responses((status = 200, description = "Paths, newest first", body = Vec<shackcore::propagation::PropPath>))
)]
async fn get_prop_paths(
    State(state): State<AppState>,
    Query(p): Query<PathParams>,
) -> Json<Vec<shackcore::propagation::PropPath>> {
    let query = shackcore::propagation::PathQuery {
        bands: list(p.bands.as_deref()),
        minutes: p.minutes.unwrap_or(30).clamp(1, 180),
        sources: list(p.sources.as_deref())
            .iter()
            .filter_map(|s| shackcore::propagation::PathSource::parse(s))
            .collect(),
        limit: p.limit.unwrap_or(8000).clamp(1, 20_000),
    };
    Json(state.prop.paths(&query))
}

/// Whether PSK Reporter's worldwide feed is followed, and for which bands.
#[utoipa::path(
    get,
    path = "/api/v1/prop/settings",
    responses((status = 200, description = "The settings", body = shackcore::propagation::PropSettings))
)]
async fn get_prop_settings(
    State(state): State<AppState>,
) -> Result<Json<shackcore::propagation::PropSettings>, ApiError> {
    Ok(Json(crate::prop::get_settings(&state.db).await?))
}

/// Changes the worldwide feed: on or off, and its bands (unknown bands are dropped).
#[utoipa::path(
    put,
    path = "/api/v1/prop/settings",
    request_body = shackcore::propagation::PropSettings,
    responses((status = 200, description = "The settings as saved", body = shackcore::propagation::PropSettings))
)]
async fn put_prop_settings(
    State(state): State<AppState>,
    Json(settings): Json<shackcore::propagation::PropSettings>,
) -> Result<Json<shackcore::propagation::PropSettings>, ApiError> {
    Ok(Json(state.prop.put_settings(settings).await?))
}

/// How the worldwide feed is doing: off, connecting, connected or retrying, and reports a
/// minute.
#[utoipa::path(
    get,
    path = "/api/v1/prop/status",
    responses((status = 200, description = "The feed's state", body = shackcore::propagation::GlobalFeedStatus))
)]
async fn get_prop_status(
    State(state): State<AppState>,
) -> Json<shackcore::propagation::GlobalFeedStatus> {
    Json(state.prop.feed_status())
}

/// The DXpedition module: its settings, how each source is doing, and the calls followed.
#[utoipa::path(
    get,
    path = "/api/v1/dxped/status",
    responses((status = 200, description = "The module's state", body = shackcore::dxped::DxpedStatus))
)]
async fn get_dxped_status(State(state): State<AppState>) -> Json<shackcore::dxped::DxpedStatus> {
    Json(state.dxped.status().await)
}

/// Whether DXpeditions are followed, and from which sources.
#[utoipa::path(
    get,
    path = "/api/v1/dxped/settings",
    responses((status = 200, description = "The settings", body = shackcore::dxped::DxpedSettings))
)]
async fn get_dxped_settings(
    State(state): State<AppState>,
) -> Result<Json<shackcore::dxped::DxpedSettings>, ApiError> {
    Ok(Json(state.dxped.settings().await?))
}

/// Switches the module and its sources on or off.
#[utoipa::path(
    put,
    path = "/api/v1/dxped/settings",
    request_body = shackcore::dxped::DxpedSettings,
    responses((status = 200, description = "The settings as saved", body = shackcore::dxped::DxpedSettings))
)]
async fn put_dxped_settings(
    State(state): State<AppState>,
    Json(settings): Json<shackcore::dxped::DxpedSettings>,
) -> Result<Json<shackcore::dxped::DxpedSettings>, ApiError> {
    Ok(Json(state.dxped.put_settings(settings).await?))
}

/// Every operation known: announced by NG3K, active in Club Log or added by hand. On now
/// first, then upcoming by start date.
#[utoipa::path(
    get,
    path = "/api/v1/dxped/directory",
    responses((status = 200, description = "The operations", body = Vec<shackcore::dxped::Dxpedition>))
)]
async fn get_dxped_directory(
    State(state): State<AppState>,
) -> Json<Vec<shackcore::dxped::Dxpedition>> {
    Json(state.dxped.directory().as_ref().clone())
}

/// What to show of the live activity.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct DxpedActivityParams {
    /// The window, in minutes back from now (1 to 180, default 30).
    minutes: Option<u32>,
    /// Comma-separated bands (`20m,40m`); all when absent.
    bands: Option<String>,
    /// Comma-separated modes or mode groups (`FT8`, `CW`, `phone`, `digital`); all when absent.
    modes: Option<String>,
    /// Comma-separated sources (`local`, `cluster`, `rbn`, `pskreporter`); all when absent.
    sources: Option<String>,
    /// One call only.
    call: Option<String>,
}

/// The followed DXpeditions actually reported within the window: one row per call, band and
/// mode, with the frequency, where it is being heard, whether this station heard it, and the
/// model's forecast for the path to this station on that band. Followed calls not reported in
/// the window are listed separately.
#[utoipa::path(
    get,
    path = "/api/v1/dxped/activity",
    params(DxpedActivityParams),
    responses((status = 200, description = "The activity, newest first", body = crate::dxped::DxpedActivity))
)]
async fn get_dxped_activity(
    State(state): State<AppState>,
    Query(p): Query<DxpedActivityParams>,
) -> Json<crate::dxped::DxpedActivity> {
    let query = shackcore::dxped::ActivityQuery {
        minutes: p.minutes.unwrap_or(30).clamp(1, 180),
        bands: list(p.bands.as_deref()),
        modes: list(p.modes.as_deref()),
        sources: list(p.sources.as_deref())
            .iter()
            .filter_map(|s| shackcore::dxped::SightingSource::parse(s))
            .collect(),
        call: p.call.filter(|c| !c.trim().is_empty()),
    };
    Json(state.dxped.activity(&query).await)
}

/// Adds a call by hand, or changes or hides one (by the call in the path).
#[utoipa::path(
    put,
    path = "/api/v1/dxped/manual/{call}",
    params(("call" = String, Path, description = "The callsign")),
    request_body = shackcore::dxped::ManualEntry,
    responses(
        (status = 200, description = "The entry as saved", body = shackcore::dxped::ManualEntry),
        (status = 400, description = "Not a callsign, or a bad date", body = ErrorResponse)
    )
)]
async fn put_dxped_manual(
    State(state): State<AppState>,
    Path(call): Path<String>,
    Json(mut entry): Json<shackcore::dxped::ManualEntry>,
) -> Result<Json<shackcore::dxped::ManualEntry>, ApiError> {
    let call = shackcore::dxped::normalise_call(&call);
    if call.len() < 3 || call.len() > 16 || !call.chars().any(|c| c.is_ascii_digit()) {
        return Err(ApiError::BadRequest(format!("{call} isn't a callsign")));
    }
    for d in [&entry.start, &entry.end].into_iter().flatten() {
        let d = d.trim();
        if !d.is_empty() && (d.len() != 10 || shackcore::dxped::parse_utc(d).is_none()) {
            return Err(ApiError::BadRequest(format!(
                "{d} isn't a date (YYYY-MM-DD)"
            )));
        }
    }
    entry.call = call;
    Ok(Json(state.dxped.put_manual(entry).await?))
}

/// Removes a call added or hidden by hand.
#[utoipa::path(
    delete,
    path = "/api/v1/dxped/manual/{call}",
    params(("call" = String, Path, description = "The callsign")),
    responses(
        (status = 204, description = "Removed"),
        (status = 404, description = "No such entry", body = ErrorResponse)
    )
)]
async fn delete_dxped_manual(
    State(state): State<AppState>,
    Path(call): Path<String>,
) -> Result<StatusCode, ApiError> {
    if state.dxped.delete_manual(&call).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound(format!("{call} wasn't added by hand")))
    }
}

/// Fetches NG3K's and Club Log's lists again now.
#[utoipa::path(
    post,
    path = "/api/v1/dxped/refresh",
    responses((status = 202, description = "Fetching"))
)]
async fn refresh_dxped(State(state): State<AppState>) -> StatusCode {
    state.dxped.refresh();
    StatusCode::ACCEPTED
}

/// Which QSOs count as "like now".
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct SeasonParams {
    /// Comma-separated bands; all when absent.
    bands: Option<String>,
    /// Minutes either side of the current UTC time of day (default 60, at most 180).
    minutes: Option<i32>,
    /// Days either side of today's date, in any year (default 30, at most 90).
    days: Option<i32>,
    /// The moment to compare with (`YYYY-MM-DDTHH:MM`, UTC); now when absent.
    at: Option<String>,
}

/// Where the log has reached at about this time of day and year, in any year: one point per
/// band and four-character square, with the number of QSOs, the latest date and how many
/// years.
#[utoipa::path(
    get,
    path = "/api/v1/prop/season",
    params(SeasonParams),
    responses((status = 200, description = "Points, most QSOs first", body = Vec<shackcore::propagation::SeasonPoint>))
)]
async fn get_prop_season(
    State(state): State<AppState>,
    Query(p): Query<SeasonParams>,
) -> Result<Json<Vec<shackcore::propagation::SeasonPoint>>, ApiError> {
    let now = p.at.clone().unwrap_or_else(|| {
        shackcore::pskreporter::iso_utc(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as i64),
        )
    });
    let (date, time) = (now.get(..10).unwrap_or(""), now.get(11..16).unwrap_or(""));
    let points = state
        .dxcc
        .season(
            date,
            time,
            p.minutes.unwrap_or(60).clamp(1, 180),
            p.days.unwrap_or(30).clamp(1, 90),
            &list(p.bands.as_deref()),
        )
        .await?;
    Ok(Json(points))
}

/// Which QSOs the award map counts.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct AwardMapParams {
    /// One band (`20m`), or every band when absent.
    band: Option<String>,
    /// `cw`, `phone` or `digital` for a mode group, or a mode as logged (`FT8`); every mode
    /// when absent.
    mode: Option<String>,
}

/// What the log has worked and confirmed (entities, zones, states, squares, islands) on a
/// band and mode, or on all of them, for shading the map.
#[utoipa::path(
    get,
    path = "/api/v1/awards/map",
    params(AwardMapParams),
    responses((status = 200, description = "Worked and confirmed, award by award", body = shackcore::history::AwardMap))
)]
async fn get_award_map(
    State(state): State<AppState>,
    Query(params): Query<AwardMapParams>,
) -> Result<Json<shackcore::history::AwardMap>, ApiError> {
    let filter = shackcore::history::MarkFilter {
        band: params.band,
        mode: params.mode,
    };
    Ok(Json(state.dxcc.award_map(&filter).await?))
}

/// Progress towards each award: targets worked and confirmed (by the sources the award
/// settings count), per band and mode group, the next milestone, and the latest new ones.
/// `band` and `mode` narrow it to one band or mode, as for the map.
#[utoipa::path(
    get,
    path = "/api/v1/awards/progress",
    params(AwardMapParams),
    responses((status = 200, description = "One summary per award", body = Vec<shackcore::progress::AwardProgress>))
)]
async fn get_award_progress(
    State(state): State<AppState>,
    Query(params): Query<AwardMapParams>,
) -> Result<Json<Vec<shackcore::progress::AwardProgress>>, ApiError> {
    let filter = shackcore::history::MarkFilter {
        band: params.band,
        mode: params.mode,
    };
    Ok(Json(
        state
            .dxcc
            .progress(&shackcore::progress::ProgressAward::ALL, &filter, false)
            .await?,
    ))
}

/// One award's progress with every target listed, worked or not, and the bands and mode
/// groups each has been worked and confirmed on.
#[utoipa::path(
    get,
    path = "/api/v1/awards/progress/{award}",
    params(("award" = shackcore::progress::ProgressAward, Path, description = "The award"), AwardMapParams),
    responses(
        (status = 200, description = "The award's progress in full", body = shackcore::progress::AwardProgress),
        (status = 400, description = "No such award", body = ErrorResponse)
    )
)]
async fn get_award_detail(
    State(state): State<AppState>,
    Path(award): Path<String>,
    Query(params): Query<AwardMapParams>,
) -> Result<Json<shackcore::progress::AwardProgress>, ApiError> {
    let award: shackcore::progress::ProgressAward =
        serde_json::from_value(serde_json::Value::String(award.clone()))
            .map_err(|_| ApiError::BadRequest(format!("no award called {award:?}")))?;
    let filter = shackcore::history::MarkFilter {
        band: params.band,
        mode: params.mode,
    };
    let mut list = state.dxcc.progress(&[award], &filter, true).await?;
    list.pop().map(Json).ok_or(ApiError::Internal)
}

/// The band and mode a station is being checked for.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct CheckParams {
    band: Option<String>,
    mode: Option<String>,
    /// The locator the station gave, if any.
    grid: Option<String>,
}

/// A callsign against the log: what it would add on this band and mode, its entity's band and
/// mode slots, and earlier QSOs with it.
#[utoipa::path(
    get,
    path = "/api/v1/stations/{call}/check",
    params(("call" = String, Path, description = "The callsign"), CheckParams),
    responses((status = 200, description = "The station's standing and history", body = crate::dxcc::StationCheck))
)]
async fn check_station(
    State(state): State<AppState>,
    Path(call): Path<String>,
    Query(params): Query<CheckParams>,
) -> Result<Json<crate::dxcc::StationCheck>, ApiError> {
    let call = call.trim().to_ascii_uppercase();
    if call.is_empty() || call.len() > 20 {
        return Err(ApiError::BadRequest("a callsign is needed".into()));
    }
    let station = crate::dxcc::Station {
        call: &call,
        band: params.band.as_deref(),
        mode: params.mode.as_deref(),
        grid: params.grid.as_deref(),
        comment: None,
    };
    Ok(Json(state.dxcc.check(station).await?))
}

/// Where the server listens for WSJT-X.
#[utoipa::path(
    get,
    path = "/api/v1/wsjtx/settings",
    responses((status = 200, description = "WSJT-X listener settings", body = WsjtxSettings))
)]
async fn get_wsjtx_settings(
    State(state): State<AppState>,
) -> Result<Json<WsjtxSettings>, ApiError> {
    Ok(Json(crate::wsjtx::get_settings(&state.db).await?))
}

/// Changes where the server listens for WSJT-X. Takes effect at once.
#[utoipa::path(
    put,
    path = "/api/v1/wsjtx/settings",
    request_body = WsjtxSettings,
    responses(
        (status = 200, description = "Saved", body = WsjtxSettings),
        (status = 400, description = "Invalid settings", body = ErrorResponse)
    )
)]
async fn put_wsjtx_settings(
    State(state): State<AppState>,
    Json(settings): Json<WsjtxSettings>,
) -> Result<Json<WsjtxSettings>, ApiError> {
    let settings = settings.validated().map_err(ApiError::BadRequest)?;
    state.wsjtx.apply(&settings).await?;
    Ok(Json(settings))
}

/// The state of the link to WSJT-X: whether the listener is up, whether WSJT-X is talking, and
/// what it last reported (frequency, mode, the station being worked).
#[utoipa::path(
    get,
    path = "/api/v1/wsjtx/status",
    responses((status = 200, description = "Link status", body = WsjtxLink))
)]
async fn get_wsjtx_status(State(state): State<AppState>) -> Json<WsjtxLink> {
    Json(state.wsjtx.status())
}

/// Recent decodes from WSJT-X, newest first. CQ decodes carry the caller's status against the
/// log, and country when DXCC data is loaded.
#[utoipa::path(
    get,
    path = "/api/v1/wsjtx/decodes",
    responses((status = 200, description = "Recent decodes", body = Vec<Decode>))
)]
async fn get_wsjtx_decodes(State(state): State<AppState>) -> Json<Vec<Decode>> {
    Json(state.wsjtx.decodes())
}

/// Asks WSJT-X (or WS, JTDX and other programs that speak its protocol) to call a station it
/// has decoded, exactly as if the operator had double-clicked the station's message: a recent
/// CQ from the station if there is one, otherwise its latest message. WSJT-X only acts if
/// "Accept UDP requests" is ticked in its Reporting settings, and doesn't say whether it did.
#[utoipa::path(
    post,
    path = "/api/v1/wsjtx/call",
    request_body = WsjtxCallRequest,
    responses(
        (status = 200, description = "Sent to WSJT-X", body = WsjtxCallResult),
        (status = 400, description = "Not a callsign", body = ErrorResponse),
        (status = 404, description = "The station hasn't been decoded", body = ErrorResponse),
        (status = 409, description = "WSJT-X is not connected", body = ErrorResponse)
    )
)]
async fn call_in_wsjtx(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Json<WsjtxCallResult>, ApiError> {
    let request: WsjtxCallRequest =
        serde_json::from_slice(&body).map_err(|e| ApiError::BadRequest(e.to_string()))?;
    let call = request.call.trim();
    if call.is_empty()
        || call.len() > 20
        || !call.chars().all(|c| c.is_ascii_alphanumeric() || c == '/')
    {
        return Err(ApiError::BadRequest(
            "call: letters, digits and '/' only, up to 20 characters".into(),
        ));
    }
    match state.wsjtx.call(call).await {
        Ok(decode) => Ok(Json(WsjtxCallResult {
            calling: shackcore::wsjtx::invites_reply(&decode.message),
            message: decode.message,
            program: state.wsjtx.status().program,
        })),
        Err(e @ CallError::NotHeard) => Err(ApiError::NotFound(e.to_string())),
        Err(e @ CallError::Send(_)) => {
            eprintln!("{e}");
            Err(ApiError::Internal)
        }
        Err(e) => Err(ApiError::Conflict(e.to_string())),
    }
}

/// Asks WSJT-X to stop transmitting: at once, as its *Halt Tx* button does (the default), or
/// after the current transmission. Like a call, it needs *Accept UDP requests* ticked in
/// WSJT-X, which doesn't say whether it acted.
#[utoipa::path(
    post,
    path = "/api/v1/wsjtx/halt",
    request_body = WsjtxHaltRequest,
    responses(
        (status = 204, description = "Sent to WSJT-X"),
        (status = 400, description = "A bad request", body = ErrorResponse),
        (status = 409, description = "WSJT-X is not connected", body = ErrorResponse)
    )
)]
async fn halt_wsjtx(State(state): State<AppState>, body: Bytes) -> Result<StatusCode, ApiError> {
    let request: WsjtxHaltRequest = if body.is_empty() {
        WsjtxHaltRequest::default()
    } else {
        serde_json::from_slice(&body).map_err(|e| ApiError::BadRequest(e.to_string()))?
    };
    match state.wsjtx.halt(request.after_this_one).await {
        Ok(()) => Ok(StatusCode::NO_CONTENT),
        Err(e @ CallError::Send(_)) => {
            eprintln!("{e}");
            Err(ApiError::Internal)
        }
        Err(e) => Err(ApiError::Conflict(e.to_string())),
    }
}

/// Sets WSJT-X up to work a station: its mode, *DX Call* and *DX Grid*, with the messages
/// made up (empty fields are left as they are). Needs *Accept UDP requests* in WSJT-X.
#[utoipa::path(
    post,
    path = "/api/v1/wsjtx/configure",
    request_body = WsjtxConfigureRequest,
    responses(
        (status = 204, description = "Sent to WSJT-X"),
        (status = 400, description = "A bad request", body = ErrorResponse),
        (status = 409, description = "WSJT-X is not connected", body = ErrorResponse)
    )
)]
async fn configure_wsjtx(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<StatusCode, ApiError> {
    let mut request: WsjtxConfigureRequest =
        serde_json::from_slice(&body).map_err(|e| ApiError::BadRequest(e.to_string()))?;
    request.mode = request.mode.trim().to_ascii_uppercase();
    request.dx_call = request.dx_call.trim().to_ascii_uppercase();
    request.dx_grid = request.dx_grid.trim().to_owned();
    if request.mode.len() > 12
        || !request
            .mode
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(ApiError::BadRequest(
            "mode: letters and digits, such as FT8".into(),
        ));
    }
    if request.dx_call.len() > 20
        || !request
            .dx_call
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '/')
    {
        return Err(ApiError::BadRequest(
            "dx_call: letters, digits and '/' only".into(),
        ));
    }
    if !request.dx_grid.is_empty() {
        match shackcore::history::grid6(&request.dx_grid) {
            Some(g) => request.dx_grid = g,
            None => {
                return Err(ApiError::BadRequest(
                    "dx_grid: a Maidenhead locator such as FN42".into(),
                ));
            }
        }
    }
    match state.wsjtx.configure(&request).await {
        Ok(()) => Ok(StatusCode::NO_CONTENT),
        Err(e @ CallError::Send(_)) => {
            eprintln!("{e}");
            Err(ApiError::Internal)
        }
        Err(e) => Err(ApiError::Conflict(e.to_string())),
    }
}

/// What the background QRZ.com work is doing: automatic lookups, the country fix, and
/// confirmation downloads.
#[utoipa::path(
    get,
    path = "/api/v1/qrz/jobs",
    responses((status = 200, description = "Background QRZ work", body = QrzJobsStatus))
)]
async fn get_qrz_jobs(State(state): State<AppState>) -> Json<QrzJobsStatus> {
    Json(state.qrz_jobs.status())
}

/// Switches automatic lookups of stations heard or spotted, and the regular download of
/// confirmations from the QRZ logbook, on or off.
#[utoipa::path(
    put,
    path = "/api/v1/qrz/automation",
    request_body = QrzAutomation,
    responses((status = 200, description = "Saved", body = QrzAutomation))
)]
async fn put_qrz_automation(
    State(state): State<AppState>,
    Json(automation): Json<QrzAutomation>,
) -> Result<Json<QrzAutomation>, ApiError> {
    Ok(Json(state.qrz_jobs.put_automation(automation).await?))
}

/// Starts correcting QSOs given the country of a station's QSL address instead of its
/// callsign's: every callsign in the log with a country is looked up (at most one a second),
/// and its QSOs whose country is QRZ's mailing country, where that differs from the
/// callsign's, are changed to the callsign's. Returns at once; follow it with `GET /qrz/jobs`.
#[utoipa::path(
    post,
    path = "/api/v1/qrz/country-fix",
    responses((status = 200, description = "Started (or already running)", body = CountryFixStatus))
)]
async fn start_country_fix(
    State(state): State<AppState>,
) -> Result<Json<CountryFixStatus>, ApiError> {
    Ok(Json(state.qrz_jobs.start_country_fix().await?))
}

/// Stops the country fix after the lookup in progress. Changes already made stay.
#[utoipa::path(
    post,
    path = "/api/v1/qrz/country-fix/cancel",
    responses((status = 200, description = "Stopping", body = CountryFixStatus))
)]
async fn cancel_country_fix(State(state): State<AppState>) -> Json<CountryFixStatus> {
    Json(state.qrz_jobs.cancel_country_fix())
}

/// Downloads confirmations from the QRZ logbook now, marking matching QSOs confirmed by QRZ.
/// QSOs not in this log are not added. Returns at once; follow it with `GET /qrz/jobs`.
#[utoipa::path(
    post,
    path = "/api/v1/qrz/confirmations",
    responses((status = 200, description = "Started (or already running)", body = ConfirmationsStatus))
)]
async fn download_qrz_confirmations(State(state): State<AppState>) -> Json<ConfirmationsStatus> {
    Json(state.qrz_jobs.download_confirmations_now())
}

/// The QRZ.com settings. The password and API key are never returned, only whether they are
/// stored.
#[utoipa::path(
    get,
    path = "/api/v1/qrz/settings",
    responses((status = 200, description = "QRZ settings", body = QrzSettings))
)]
async fn get_qrz_settings(State(state): State<AppState>) -> Result<Json<QrzSettings>, ApiError> {
    Ok(Json(state.qrz.settings().await?))
}

/// Replaces the QRZ.com settings. A password or API key left out is kept; an empty one is
/// removed. Secrets are stored encrypted with a key kept on this computer.
#[utoipa::path(
    put,
    path = "/api/v1/qrz/settings",
    request_body = QrzSettingsInput,
    responses(
        (status = 200, description = "Stored", body = QrzSettings),
        (status = 400, description = "Invalid settings", body = ErrorResponse)
    )
)]
async fn put_qrz_settings(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Json<QrzSettings>, ApiError> {
    let mut input: QrzSettingsInput =
        serde_json::from_slice(&body).map_err(|e| ApiError::BadRequest(e.to_string()))?;
    input
        .normalise()
        .map_err(|problems| ApiError::BadRequest(problems.join("; ")))?;
    Ok(Json(state.qrz.put_settings(&input).await?))
}

/// Tries the stored QRZ settings: logs in for lookups, and asks the logbook for its status.
#[utoipa::path(
    post,
    path = "/api/v1/qrz/test",
    responses((status = 200, description = "What worked", body = QrzTestResult))
)]
async fn test_qrz(State(state): State<AppState>) -> Result<Json<QrzTestResult>, ApiError> {
    Ok(Json(state.qrz.test().await?))
}

/// Options for a callsign lookup.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct CallsignLookupParams {
    /// Ask QRZ even if a recent answer is saved.
    refresh: Option<bool>,
}

/// Looks a callsign up on QRZ.com. Answers are saved for 30 days; when QRZ can't be reached an
/// older saved answer is returned with `stale` set.
#[utoipa::path(
    get,
    path = "/api/v1/lookup/{call}",
    params(("call" = String, Path, description = "Callsign"), CallsignLookupParams),
    responses(
        (status = 200, description = "What QRZ knows", body = CallsignInfo),
        (status = 400, description = "Not a callsign", body = ErrorResponse),
        (status = 404, description = "QRZ has no record of it", body = ErrorResponse),
        (status = 409, description = "Lookups aren't set up", body = ErrorResponse),
        (status = 502, description = "QRZ refused or couldn't be reached", body = ErrorResponse)
    )
)]
async fn lookup_callsign(
    State(state): State<AppState>,
    Path(call): Path<String>,
    Query(params): Query<CallsignLookupParams>,
) -> Result<Response, ApiError> {
    let call = call.trim();
    if call.len() < 3
        || call.len() > 20
        || !call.chars().all(|c| c.is_ascii_alphanumeric() || c == '/')
    {
        return Err(ApiError::BadRequest(
            "call: 3 to 20 letters, digits and '/'".into(),
        ));
    }
    match state
        .qrz
        .lookup(call, params.refresh.unwrap_or(false))
        .await
    {
        Ok(info) => Ok(Json(info).into_response()),
        Err(e @ LookupError::NotFound) => Err(ApiError::NotFound(e.to_string())),
        Err(e @ LookupError::NotConfigured) => Err(ApiError::Conflict(e.to_string())),
        Err(LookupError::Database(e)) => Err(e.into()),
        Err(e) => Ok((
            StatusCode::BAD_GATEWAY,
            Json(ErrorResponse {
                error: e.to_string(),
            }),
        )
            .into_response()),
    }
}

/// How upload to the QRZ logbook stands: last run, QSOs waiting, and QSOs QRZ refused.
#[utoipa::path(
    get,
    path = "/api/v1/qrz/sync",
    responses((status = 200, description = "Upload status", body = QrzSyncStatus))
)]
async fn get_qrz_sync(State(state): State<AppState>) -> Result<Json<QrzSyncStatus>, ApiError> {
    Ok(Json(state.qrz.sync_status().await?))
}

/// Uploads waiting QSOs to the QRZ logbook now (up to 200 at a time), instead of waiting for
/// the next background run.
#[utoipa::path(
    post,
    path = "/api/v1/qrz/sync",
    responses((status = 200, description = "What the run did", body = QrzSyncReport))
)]
async fn run_qrz_sync(State(state): State<AppState>) -> Result<Json<QrzSyncReport>, ApiError> {
    Ok(Json(state.qrz.sync_now().await?))
}

/// Tries the QSOs QRZ refused again at the next upload.
#[utoipa::path(
    post,
    path = "/api/v1/qrz/sync/retry",
    responses((status = 200, description = "Upload status", body = QrzSyncStatus))
)]
async fn retry_qrz_sync(State(state): State<AppState>) -> Result<Json<QrzSyncStatus>, ApiError> {
    state.qrz.retry_failed().await?;
    Ok(Json(state.qrz.sync_status().await?))
}

/// Whether the server follows PSK Reporter's live feed of reports of this station.
#[utoipa::path(
    get,
    path = "/api/v1/pskreporter/settings",
    responses((status = 200, description = "PSK Reporter settings", body = PskReporterSettings))
)]
async fn get_pskreporter_settings(
    State(state): State<AppState>,
) -> Result<Json<PskReporterSettings>, ApiError> {
    Ok(Json(crate::pskreporter::get_settings(&state.db).await?))
}

/// Switches PSK Reporter on or off. Takes effect at once.
#[utoipa::path(
    put,
    path = "/api/v1/pskreporter/settings",
    request_body = PskReporterSettings,
    responses((status = 200, description = "Saved", body = PskReporterSettings))
)]
async fn put_pskreporter_settings(
    State(state): State<AppState>,
    Json(settings): Json<PskReporterSettings>,
) -> Result<Json<PskReporterSettings>, ApiError> {
    state.pskreporter.apply(&settings).await?;
    Ok(Json(settings))
}

/// The link to PSK Reporter's live feed, how many reports are held, and the credit to show.
#[utoipa::path(
    get,
    path = "/api/v1/pskreporter/status",
    responses((status = 200, description = "Link status", body = PskReporterStatus))
)]
async fn get_pskreporter_status(State(state): State<AppState>) -> Json<PskReporterStatus> {
    Json(state.pskreporter.status())
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct PskReportParams {
    /// Only reports from the last this many minutes, 1 to 120 (default 30).
    max_age_minutes: Option<u32>,
}

/// Reports of this station from PSK Reporter, newest first. Each receiver carries its
/// position and, with DXCC data loaded, its country.
#[utoipa::path(
    get,
    path = "/api/v1/pskreporter/reports",
    params(PskReportParams),
    responses((status = 200, description = "Reports", body = Vec<PskReport>))
)]
async fn list_psk_reports(
    State(state): State<AppState>,
    Query(params): Query<PskReportParams>,
) -> Json<Vec<PskReport>> {
    let minutes = params.max_age_minutes.unwrap_or(30).clamp(1, KEEP_MINUTES);
    Json(state.pskreporter.reports(minutes))
}

/// Which awards spots and decodes are checked against, and which confirmations count.
#[utoipa::path(
    get,
    path = "/api/v1/awards/settings",
    responses((status = 200, description = "Award settings", body = AwardSettings))
)]
async fn get_award_settings(
    State(state): State<AppState>,
) -> Result<Json<AwardSettings>, ApiError> {
    Ok(Json(state.dxcc.settings().await?))
}

/// Saves the award settings. Spots read afterwards, and decodes from then on, use them.
#[utoipa::path(
    put,
    path = "/api/v1/awards/settings",
    request_body = AwardSettings,
    responses((status = 200, description = "Saved", body = AwardSettings))
)]
async fn put_award_settings(
    State(state): State<AppState>,
    Json(settings): Json<AwardSettings>,
) -> Result<Json<AwardSettings>, ApiError> {
    Ok(Json(state.dxcc.put_settings(settings).await?))
}

fn lotw_error(e: crate::lotw::LotwError) -> ApiError {
    match e {
        crate::lotw::LotwError::Problem(p) => ApiError::Conflict(p),
        crate::lotw::LotwError::Database(e) => e.into(),
    }
}

/// LoTW settings. The passwords are never returned, only whether they are stored.
#[utoipa::path(
    get,
    path = "/api/v1/lotw/settings",
    responses((status = 200, description = "LoTW settings", body = shackcore::lotw::LotwSettings))
)]
async fn get_lotw_settings(
    State(state): State<AppState>,
) -> Result<Json<shackcore::lotw::LotwSettings>, ApiError> {
    Ok(Json(state.lotw.settings().await?))
}

/// Saves the LoTW settings. Passwords left out are kept; empty ones are removed. Switching
/// upload on for the first time sets the upload start date to today, unless one is given.
#[utoipa::path(
    put,
    path = "/api/v1/lotw/settings",
    request_body = shackcore::lotw::LotwSettingsInput,
    responses(
        (status = 200, description = "Saved", body = shackcore::lotw::LotwSettings),
        (status = 409, description = "Not usable as given", body = ErrorResponse)
    )
)]
async fn put_lotw_settings(
    State(state): State<AppState>,
    Json(input): Json<shackcore::lotw::LotwSettingsInput>,
) -> Result<Json<shackcore::lotw::LotwSettings>, ApiError> {
    state
        .lotw
        .put_settings(input)
        .await
        .map(Json)
        .map_err(lotw_error)
}

/// How LoTW sync stands: settings, TQSL, what is waiting, and the last runs.
#[utoipa::path(
    get,
    path = "/api/v1/lotw/status",
    responses((status = 200, description = "LoTW status", body = shackcore::lotw::LotwStatus))
)]
async fn get_lotw_status(
    State(state): State<AppState>,
) -> Result<Json<shackcore::lotw::LotwStatus>, ApiError> {
    Ok(Json(state.lotw.status().await?))
}

/// Checks the LoTW login and that TQSL can be run.
#[utoipa::path(
    post,
    path = "/api/v1/lotw/test",
    responses((status = 200, description = "What was found", body = shackcore::lotw::LotwTestResult))
)]
async fn test_lotw(
    State(state): State<AppState>,
) -> Result<Json<shackcore::lotw::LotwTestResult>, ApiError> {
    Ok(Json(state.lotw.test().await?))
}

/// Whether to download every confirmation again.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct LotwDownloadParams {
    /// `true` to ask for every confirmation, not just those since the last download.
    full: Option<bool>,
}

/// Downloads confirmations from LoTW now and marks the matching QSOs.
#[utoipa::path(
    post,
    path = "/api/v1/lotw/download",
    params(LotwDownloadParams),
    responses(
        (status = 200, description = "What the download did", body = shackcore::lotw::QslDownloadReport),
        (status = 409, description = "Not set up, or LoTW refused", body = ErrorResponse)
    )
)]
async fn download_lotw(
    State(state): State<AppState>,
    Query(params): Query<LotwDownloadParams>,
) -> Result<Json<shackcore::lotw::QslDownloadReport>, ApiError> {
    state
        .lotw
        .download(params.full.unwrap_or(false))
        .await
        .map(Json)
        .map_err(lotw_error)
}

/// Signs the waiting QSOs with TQSL and uploads them to LoTW now.
#[utoipa::path(
    post,
    path = "/api/v1/lotw/upload",
    responses(
        (status = 200, description = "What the upload did", body = shackcore::lotw::LotwUploadReport),
        (status = 409, description = "Not set up, or TQSL couldn't run", body = ErrorResponse)
    )
)]
async fn upload_lotw(
    State(state): State<AppState>,
) -> Result<Json<shackcore::lotw::LotwUploadReport>, ApiError> {
    state.lotw.upload().await.map(Json).map_err(lotw_error)
}

fn eqsl_error(e: crate::eqsl::EqslError) -> ApiError {
    match e {
        crate::eqsl::EqslError::Problem(p) => ApiError::Conflict(p),
        crate::eqsl::EqslError::Database(e) => e.into(),
    }
}

/// eQSL settings. The password is never returned, only whether it is stored.
#[utoipa::path(
    get,
    path = "/api/v1/eqsl/settings",
    responses((status = 200, description = "eQSL settings", body = shackcore::eqsl::EqslSettings))
)]
async fn get_eqsl_settings(
    State(state): State<AppState>,
) -> Result<Json<shackcore::eqsl::EqslSettings>, ApiError> {
    Ok(Json(state.eqsl.settings().await?))
}

/// Saves the eQSL settings. A password left out is kept; an empty one is removed. Switching
/// upload on for the first time sets the upload start date to today, unless one is given.
#[utoipa::path(
    put,
    path = "/api/v1/eqsl/settings",
    request_body = shackcore::eqsl::EqslSettingsInput,
    responses(
        (status = 200, description = "Saved", body = shackcore::eqsl::EqslSettings),
        (status = 409, description = "Not usable as given", body = ErrorResponse)
    )
)]
async fn put_eqsl_settings(
    State(state): State<AppState>,
    Json(input): Json<shackcore::eqsl::EqslSettingsInput>,
) -> Result<Json<shackcore::eqsl::EqslSettings>, ApiError> {
    state
        .eqsl
        .put_settings(input)
        .await
        .map(Json)
        .map_err(eqsl_error)
}

/// How eQSL sync stands: settings, what is waiting, refused QSOs and the last runs.
#[utoipa::path(
    get,
    path = "/api/v1/eqsl/status",
    responses((status = 200, description = "eQSL status", body = shackcore::eqsl::EqslStatus))
)]
async fn get_eqsl_status(
    State(state): State<AppState>,
) -> Result<Json<shackcore::eqsl::EqslStatus>, ApiError> {
    Ok(Json(state.eqsl.status().await?))
}

/// Checks the eQSL login.
#[utoipa::path(
    post,
    path = "/api/v1/eqsl/test",
    responses((status = 200, description = "What was found", body = shackcore::eqsl::EqslTestResult))
)]
async fn test_eqsl(
    State(state): State<AppState>,
) -> Result<Json<shackcore::eqsl::EqslTestResult>, ApiError> {
    Ok(Json(state.eqsl.test().await?))
}

/// Downloads the eQSL inbox now and marks the matching QSOs.
#[utoipa::path(
    post,
    path = "/api/v1/eqsl/download",
    params(LotwDownloadParams),
    responses(
        (status = 200, description = "What the download did", body = shackcore::lotw::QslDownloadReport),
        (status = 409, description = "Not set up, or eQSL refused", body = ErrorResponse)
    )
)]
async fn download_eqsl(
    State(state): State<AppState>,
    Query(params): Query<LotwDownloadParams>,
) -> Result<Json<shackcore::lotw::QslDownloadReport>, ApiError> {
    state
        .eqsl
        .download(params.full.unwrap_or(false))
        .await
        .map(Json)
        .map_err(eqsl_error)
}

/// Uploads every waiting QSO to eQSL now, 2,000 at a time until none are left.
#[utoipa::path(
    post,
    path = "/api/v1/eqsl/upload",
    responses(
        (status = 200, description = "What the upload did", body = shackcore::eqsl::EqslUploadReport),
        (status = 409, description = "Not set up, or eQSL refused", body = ErrorResponse)
    )
)]
async fn upload_eqsl(
    State(state): State<AppState>,
) -> Result<Json<shackcore::eqsl::EqslUploadReport>, ApiError> {
    state.eqsl.upload(true).await.map(Json).map_err(eqsl_error)
}

/// Forgets which QSOs eQSL refused, so the next upload tries them again.
#[utoipa::path(
    post,
    path = "/api/v1/eqsl/retry",
    responses((status = 204, description = "They will be tried again"))
)]
async fn retry_eqsl(State(state): State<AppState>) -> Result<StatusCode, ApiError> {
    state.eqsl.retry_failed().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// How the IOTA directory stands.
#[utoipa::path(
    get,
    path = "/api/v1/iota/status",
    responses((status = 200, description = "IOTA directory status", body = shackcore::iota::IotaStatus))
)]
async fn get_iota_status(
    State(state): State<AppState>,
) -> Result<Json<shackcore::iota::IotaStatus>, ApiError> {
    Ok(Json(state.iota.status().await?))
}

/// Downloads the IOTA directory from the IOTA programme's website.
#[utoipa::path(
    post,
    path = "/api/v1/iota/update",
    responses(
        (status = 200, description = "Updated", body = shackcore::iota::IotaStatus),
        (status = 409, description = "The website couldn't be reached or its files read", body = ErrorResponse)
    )
)]
async fn update_iota(
    State(state): State<AppState>,
) -> Result<Json<shackcore::iota::IotaStatus>, ApiError> {
    state
        .iota
        .update()
        .await
        .map(Json)
        .map_err(ApiError::Conflict)
}

/// Loads the IOTA directory from the text of files downloaded by hand.
#[utoipa::path(
    put,
    path = "/api/v1/iota/directory",
    request_body = crate::iota::IotaFiles,
    responses(
        (status = 200, description = "Loaded", body = shackcore::iota::IotaStatus),
        (status = 409, description = "The files couldn't be read", body = ErrorResponse)
    )
)]
async fn load_iota(
    State(state): State<AppState>,
    Json(files): Json<crate::iota::IotaFiles>,
) -> Result<Json<shackcore::iota::IotaStatus>, ApiError> {
    state
        .iota
        .load(files)
        .await
        .map(Json)
        .map_err(ApiError::Conflict)
}

/// QSOs with no IOTA reference that may count for a group, with the evidence. Empty until
/// the directory has been loaded.
#[utoipa::path(
    get,
    path = "/api/v1/iota/suggestions",
    responses((status = 200, description = "Suggestions, newest QSO first", body = Vec<shackcore::iota::IotaSuggestion>))
)]
async fn iota_suggestions(
    State(state): State<AppState>,
) -> Result<Json<Vec<shackcore::iota::IotaSuggestion>>, ApiError> {
    Ok(Json(state.iota.suggestions().await?))
}

/// Gives QSOs their IOTA references. QSOs that already have one are left alone.
#[utoipa::path(
    post,
    path = "/api/v1/iota/apply",
    request_body = crate::iota::IotaApply,
    responses(
        (status = 200, description = "How many changed", body = crate::iota::IotaChanged),
        (status = 409, description = "A reference wasn't valid; nothing changed", body = ErrorResponse)
    )
)]
async fn apply_iota(
    State(state): State<AppState>,
    Json(request): Json<crate::iota::IotaApply>,
) -> Result<Json<crate::iota::IotaChanged>, ApiError> {
    state
        .iota
        .apply(request)
        .await
        .map(Json)
        .map_err(ApiError::Conflict)
}

/// Marks QSOs as not counting for IOTA, so the finder leaves them out (or, with `undo`,
/// considers them again).
#[utoipa::path(
    post,
    path = "/api/v1/iota/dismiss",
    request_body = crate::iota::IotaDismiss,
    responses((status = 200, description = "How many changed", body = crate::iota::IotaChanged))
)]
async fn dismiss_iota(
    State(state): State<AppState>,
    Json(request): Json<crate::iota::IotaDismiss>,
) -> Result<Json<crate::iota::IotaChanged>, ApiError> {
    Ok(Json(state.iota.dismiss(request).await?))
}

/// Considers every dismissed QSO again.
#[utoipa::path(
    post,
    path = "/api/v1/iota/undismiss",
    responses((status = 200, description = "How many changed", body = crate::iota::IotaChanged))
)]
async fn undismiss_iota(
    State(state): State<AppState>,
) -> Result<Json<crate::iota::IotaChanged>, ApiError> {
    Ok(Json(state.iota.undismiss_all().await?))
}

fn clublog_error(e: crate::clublog::ClublogError) -> ApiError {
    match e {
        crate::clublog::ClublogError::Problem(p) => ApiError::Conflict(p),
        crate::clublog::ClublogError::Database(e) => e.into(),
    }
}

/// Club Log settings. The API token is never returned, only whether it is stored.
#[utoipa::path(
    get,
    path = "/api/v1/clublog/settings",
    responses((status = 200, description = "Club Log settings", body = shackcore::clublog::ClublogSettings))
)]
async fn get_clublog_settings(
    State(state): State<AppState>,
) -> Result<Json<shackcore::clublog::ClublogSettings>, ApiError> {
    Ok(Json(state.clublog.settings().await?))
}

/// Saves the Club Log settings. A token left out is kept; an empty one is removed. Switching
/// upload on for the first time sets the upload start date to today, unless one is given.
#[utoipa::path(
    put,
    path = "/api/v1/clublog/settings",
    request_body = shackcore::clublog::ClublogSettingsInput,
    responses(
        (status = 200, description = "Saved", body = shackcore::clublog::ClublogSettings),
        (status = 409, description = "Not usable as given", body = ErrorResponse)
    )
)]
async fn put_clublog_settings(
    State(state): State<AppState>,
    Json(input): Json<shackcore::clublog::ClublogSettingsInput>,
) -> Result<Json<shackcore::clublog::ClublogSettings>, ApiError> {
    state
        .clublog
        .put_settings(input)
        .await
        .map(Json)
        .map_err(clublog_error)
}

/// How Club Log sync stands: settings, what is waiting, refused QSOs and the last runs.
#[utoipa::path(
    get,
    path = "/api/v1/clublog/status",
    responses((status = 200, description = "Club Log status", body = shackcore::clublog::ClublogStatus))
)]
async fn get_clublog_status(
    State(state): State<AppState>,
) -> Result<Json<shackcore::clublog::ClublogStatus>, ApiError> {
    Ok(Json(state.clublog.status().await?))
}

/// Checks the Club Log API token.
#[utoipa::path(
    post,
    path = "/api/v1/clublog/test",
    responses((status = 200, description = "What was found", body = shackcore::clublog::ClublogTestResult))
)]
async fn test_clublog(
    State(state): State<AppState>,
) -> Result<Json<shackcore::clublog::ClublogTestResult>, ApiError> {
    Ok(Json(state.clublog.test().await?))
}

/// Downloads Club Log's log matches now and marks the matching QSOs.
#[utoipa::path(
    post,
    path = "/api/v1/clublog/download",
    params(LotwDownloadParams),
    responses(
        (status = 200, description = "What the download did", body = shackcore::lotw::QslDownloadReport),
        (status = 409, description = "Not set up, or Club Log refused", body = ErrorResponse)
    )
)]
async fn download_clublog(
    State(state): State<AppState>,
    Query(params): Query<LotwDownloadParams>,
) -> Result<Json<shackcore::lotw::QslDownloadReport>, ApiError> {
    state
        .clublog
        .download(params.full.unwrap_or(false))
        .await
        .map(Json)
        .map_err(clublog_error)
}

/// Uploads every waiting QSO to Club Log now, 2,000 at a time until none are left.
#[utoipa::path(
    post,
    path = "/api/v1/clublog/upload",
    responses(
        (status = 200, description = "What the upload did", body = shackcore::clublog::ClublogUploadReport),
        (status = 409, description = "Not set up, or Club Log refused", body = ErrorResponse)
    )
)]
async fn upload_clublog(
    State(state): State<AppState>,
) -> Result<Json<shackcore::clublog::ClublogUploadReport>, ApiError> {
    state
        .clublog
        .upload(true)
        .await
        .map(Json)
        .map_err(clublog_error)
}

/// Forgets which QSOs Club Log refused, so the next upload tries them again.
#[utoipa::path(
    post,
    path = "/api/v1/clublog/retry",
    responses((status = 204, description = "They will be tried again"))
)]
async fn retry_clublog(State(state): State<AppState>) -> Result<StatusCode, ApiError> {
    state.clublog.retry_failed().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The watch list: callsigns and patterns whose spots and decodes are marked.
#[utoipa::path(
    get,
    path = "/api/v1/watchlist",
    responses((status = 200, description = "The watch list", body = Vec<WatchEntry>))
)]
async fn get_watchlist(State(state): State<AppState>) -> Result<Json<Vec<WatchEntry>>, ApiError> {
    Ok(Json(state.dxcc.watchlist().await?))
}

/// Replaces the watch list. Patterns are upper-cased; empty or unusable ones (anything but
/// letters, digits, `/`, `*` and `?`) are dropped, and a pattern given twice is kept once.
#[utoipa::path(
    put,
    path = "/api/v1/watchlist",
    request_body = Vec<WatchEntry>,
    responses((status = 200, description = "The watch list as saved", body = Vec<WatchEntry>))
)]
async fn put_watchlist(
    State(state): State<AppState>,
    Json(entries): Json<Vec<WatchEntry>>,
) -> Result<Json<Vec<WatchEntry>>, ApiError> {
    Ok(Json(state.dxcc.put_watchlist(entries).await?))
}

/// The station's equipment: radios, antennas, what is in use, and what forecasts assume of
/// the station at the other end.
#[utoipa::path(
    get,
    path = "/api/v1/equipment",
    responses((status = 200, description = "The equipment", body = shackcore::equipment::Equipment))
)]
async fn get_equipment(
    State(state): State<AppState>,
) -> Result<Json<shackcore::equipment::Equipment>, ApiError> {
    Ok(Json(store::get_equipment(&state.db).await?))
}

/// Replaces the station's equipment. Choices of radios and antennas that no longer exist are
/// dropped from what is in use. Every client hears of it (`equipment_changed`).
#[utoipa::path(
    put,
    path = "/api/v1/equipment",
    request_body = shackcore::equipment::Equipment,
    responses(
        (status = 200, description = "The equipment as saved", body = shackcore::equipment::Equipment),
        (status = 400, description = "Something is wrong with it: every problem, separated by \"; \"", body = ErrorResponse)
    )
)]
async fn put_equipment(
    State(state): State<AppState>,
    Json(mut equipment): Json<shackcore::equipment::Equipment>,
) -> Result<Json<shackcore::equipment::Equipment>, ApiError> {
    equipment
        .normalise()
        .map_err(|errors| ApiError::BadRequest(errors.join("; ")))?;
    store::put_equipment(&state.db, &equipment).await?;
    state
        .events
        .publish(ServerEvent::Equipment(Box::new(equipment.clone())));
    Ok(Json(equipment))
}

/// Sets what is in use: the radio and the power as given (none: the first radio, and its
/// usual power), and the antenna on each band given (bands not given keep theirs). Every
/// client hears of it (`equipment_changed`).
#[utoipa::path(
    put,
    path = "/api/v1/equipment/in-use",
    request_body = shackcore::equipment::InUse,
    responses(
        (status = 200, description = "The equipment, with what is in use", body = shackcore::equipment::Equipment),
        (status = 400, description = "A choice that doesn't fit the equipment", body = ErrorResponse)
    )
)]
async fn put_equipment_in_use(
    State(state): State<AppState>,
    Json(mut in_use): Json<shackcore::equipment::InUse>,
) -> Result<Json<shackcore::equipment::Equipment>, ApiError> {
    let mut equipment = store::get_equipment(&state.db).await?;
    // Bands not mentioned keep their antenna.
    for (band, id) in &equipment.in_use.antennas {
        in_use
            .antennas
            .entry(band.clone())
            .or_insert_with(|| id.clone());
    }
    equipment
        .set_in_use(in_use)
        .map_err(|errors| ApiError::BadRequest(errors.join("; ")))?;
    store::put_equipment(&state.db, &equipment).await?;
    state
        .events
        .publish(ServerEvent::Equipment(Box::new(equipment.clone())));
    Ok(Json(equipment))
}

/// How the radio is set up to be controlled.
#[utoipa::path(
    get,
    path = "/api/v1/rig/settings",
    responses((status = 200, description = "Rig settings", body = RigSettings))
)]
async fn get_rig_settings(State(state): State<AppState>) -> Result<Json<RigSettings>, ApiError> {
    Ok(Json(crate::rig::get_settings(&state.db).await?))
}

/// Saves the radio settings and reconnects with them (starting or stopping a managed
/// rigctld as needed).
#[utoipa::path(
    put,
    path = "/api/v1/rig/settings",
    request_body = RigSettings,
    responses(
        (status = 200, description = "Saved", body = RigSettings),
        (status = 400, description = "Invalid settings", body = ErrorResponse)
    )
)]
async fn put_rig_settings(
    State(state): State<AppState>,
    Json(settings): Json<RigSettings>,
) -> Result<Json<RigSettings>, ApiError> {
    let settings = settings.validated().map_err(ApiError::BadRequest)?;
    state.rig.apply(&settings).await?;
    Ok(Json(settings))
}

/// What the radio is doing: frequency, mode, PTT, meters, and the link to it.
#[utoipa::path(
    get,
    path = "/api/v1/rig/state",
    responses((status = 200, description = "Rig state", body = RigState))
)]
async fn get_rig_state(State(state): State<AppState>) -> Json<RigState> {
    Json(state.rig.state())
}

/// The radio models Hamlib's rigctld can drive (from `rigctld -l`).
#[utoipa::path(
    get,
    path = "/api/v1/rig/models",
    responses(
        (status = 200, description = "Models", body = Vec<RigModel>),
        (status = 404, description = "rigctld wasn't found", body = ErrorResponse)
    )
)]
async fn list_rig_models(State(state): State<AppState>) -> Result<Json<Vec<RigModel>>, ApiError> {
    state
        .rig
        .models()
        .await
        .map(Json)
        .map_err(ApiError::NotFound)
}

/// Where to tune the radio.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
struct TuneRequest {
    /// The frequency in hertz…
    freq_hz: Option<u64>,
    /// …or as typed: `14.074` (MHz), `14074` (kHz), `14.074.00`.
    freq: Option<String>,
    /// A log mode (`SSB`, `CW`, `FT8`): the radio is put in the mode that suits it there.
    /// Left out, the radio's mode is left alone.
    mode: Option<String>,
}

/// Tunes the radio, as for a spot.
#[utoipa::path(
    post,
    path = "/api/v1/rig/tune",
    request_body = TuneRequest,
    responses(
        (status = 200, description = "Tuned", body = RigState),
        (status = 400, description = "No usable frequency", body = ErrorResponse),
        (status = 409, description = "The radio isn't connected or refused", body = ErrorResponse)
    )
)]
async fn tune_rig(
    State(state): State<AppState>,
    Json(req): Json<TuneRequest>,
) -> Result<Json<RigState>, ApiError> {
    let freq_hz = req
        .freq_hz
        .or_else(|| req.freq.as_deref().and_then(parse_freq))
        .ok_or_else(|| ApiError::BadRequest("give a frequency, such as 14.074 or 14074".into()))?;
    state
        .rig
        .tune(
            freq_hz,
            req.mode.as_deref().filter(|m| !m.trim().is_empty()),
        )
        .await
        .map_err(ApiError::Conflict)?;
    Ok(Json(state.rig.state()))
}

/// A rig mode to set.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
struct RigModeRequest {
    /// Hamlib's name: `USB`, `LSB`, `CW`, `CWR`, `AM`, `FM`, `RTTY`, `PKTUSB`…
    rig_mode: String,
    /// Receive bandwidth in hertz; 0 or absent for the radio's usual width.
    passband_hz: Option<i32>,
}

/// Sets the radio's mode.
#[utoipa::path(
    post,
    path = "/api/v1/rig/mode",
    request_body = RigModeRequest,
    responses(
        (status = 200, description = "Set", body = RigState),
        (status = 409, description = "The radio isn't connected or refused", body = ErrorResponse)
    )
)]
async fn set_rig_mode(
    State(state): State<AppState>,
    Json(req): Json<RigModeRequest>,
) -> Result<Json<RigState>, ApiError> {
    let rig_mode = req.rig_mode.trim().to_ascii_uppercase();
    if rig_mode.is_empty() || !rig_mode.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(ApiError::BadRequest("give a mode such as USB or CW".into()));
    }
    state
        .rig
        .command(crate::rig::Command::Mode {
            rig_mode,
            passband_hz: req.passband_hz.unwrap_or(0),
        })
        .await
        .map_err(ApiError::Conflict)?;
    Ok(Json(state.rig.state()))
}

/// Keying the radio.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
struct PttRequest {
    on: bool,
}

/// Keys or unkeys the radio. Keying lasts three seconds: repeat it (every second or so) while
/// the key is held. Transmissions are also cut off after the configured time-out.
#[utoipa::path(
    post,
    path = "/api/v1/rig/ptt",
    request_body = PttRequest,
    responses(
        (status = 200, description = "Done", body = RigState),
        (status = 409, description = "The radio isn't connected or refused", body = ErrorResponse)
    )
)]
async fn set_rig_ptt(
    State(state): State<AppState>,
    Json(req): Json<PttRequest>,
) -> Result<Json<RigState>, ApiError> {
    state
        .rig
        .command(crate::rig::Command::Ptt(req.on))
        .await
        .map_err(ApiError::Conflict)?;
    Ok(Json(state.rig.state()))
}

/// Changes one of the radio's controls, or its band: `{"id": "split_offset", "value": 1000}`,
/// `{"id": "func.NB", "value": 1}`, `{"id": "band", "text": "20m"}`. Which controls a radio has
/// is in the rig state's `features`; see `ControlRequest` for every id.
#[utoipa::path(
    post,
    path = "/api/v1/rig/control",
    request_body = shackcore::rigcaps::ControlRequest,
    responses(
        (status = 200, description = "Done", body = RigState),
        (status = 409, description = "The radio isn't connected, hasn't this control, or refused", body = ErrorResponse)
    )
)]
async fn set_rig_control(
    State(state): State<AppState>,
    Json(req): Json<shackcore::rigcaps::ControlRequest>,
) -> Result<Json<RigState>, ApiError> {
    let id = req.id.trim();
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_'))
    {
        return Err(ApiError::BadRequest(
            "give a control id, such as split or func.NB".into(),
        ));
    }
    if req.text.as_deref().is_some_and(|t| {
        !t.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-' | '_'))
    }) {
        return Err(ApiError::BadRequest(
            "that value has characters a control can't take".into(),
        ));
    }
    let req = shackcore::rigcaps::ControlRequest {
        id: id.to_owned(),
        ..req
    };
    state
        .rig
        .command(crate::rig::Command::Control(req))
        .await
        .map_err(ApiError::Conflict)?;
    Ok(Json(state.rig.state()))
}

/// What the connected radio can do, as Hamlib describes it (`rigctld`'s `dump_caps`).
#[utoipa::path(
    get,
    path = "/api/v1/rig/caps",
    responses(
        (status = 200, description = "The radio's capabilities", body = shackcore::rigcaps::RigCaps),
        (status = 404, description = "No radio connected", body = ErrorResponse)
    )
)]
async fn get_rig_caps(
    State(state): State<AppState>,
) -> Result<Json<shackcore::rigcaps::RigCaps>, ApiError> {
    state
        .rig
        .caps()
        .map(Json)
        .ok_or_else(|| ApiError::NotFound("no radio is connected".into()))
}

/// The Hamlib `rigctld` programs on this computer, the one in use, and whether Hamlib can be
/// installed from here.
#[utoipa::path(
    get,
    path = "/api/v1/rig/hamlib",
    responses((status = 200, description = "Hamlib on this computer", body = crate::hamlib::HamlibInfo))
)]
async fn get_hamlib(
    State(state): State<AppState>,
) -> Result<Json<crate::hamlib::HamlibInfo>, ApiError> {
    crate::hamlib::info(&state.rig)
        .await
        .map(Json)
        .map_err(ApiError::Conflict)
}

/// Hamlib's releases on GitHub, newest first, with the build for this computer where Hamlib
/// publishes one (Windows).
#[utoipa::path(
    get,
    path = "/api/v1/rig/hamlib/releases",
    responses(
        (status = 200, description = "Releases", body = Vec<crate::hamlib::HamlibRelease>),
        (status = 409, description = "GitHub couldn't be reached", body = ErrorResponse)
    )
)]
async fn list_hamlib_releases(
    State(state): State<AppState>,
) -> Result<Json<Vec<crate::hamlib::HamlibRelease>>, ApiError> {
    crate::hamlib::releases(&state.rig)
        .await
        .map(Json)
        .map_err(ApiError::Conflict)
}

/// A Hamlib release to install.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
struct HamlibInstallRequest {
    /// `4.7.2`
    version: String,
}

/// Downloads a Hamlib release from GitHub, checks it against its published checksum, unpacks it
/// into the server's data folder, and switches the radio settings to its `rigctld`
/// (reconnecting).
#[utoipa::path(
    post,
    path = "/api/v1/rig/hamlib/install",
    request_body = HamlibInstallRequest,
    responses(
        (status = 200, description = "Installed and in use", body = crate::hamlib::HamlibInfo),
        (status = 409, description = "Couldn't install it", body = ErrorResponse)
    )
)]
async fn install_hamlib(
    State(state): State<AppState>,
    Json(req): Json<HamlibInstallRequest>,
) -> Result<Json<crate::hamlib::HamlibInfo>, ApiError> {
    let path = crate::hamlib::install(&state.rig, &req.version)
        .await
        .map_err(ApiError::Conflict)?;
    let mut settings = crate::rig::get_settings(&state.db).await?;
    settings.rigctld_path = path.display().to_string();
    state.rig.apply(&settings).await?;
    crate::hamlib::info(&state.rig)
        .await
        .map(Json)
        .map_err(ApiError::Conflict)
}

/// A stream of live events as server-sent events: `cluster_status` (sent first, then on every
/// change), `spot` (a new spot), `cluster_line` (a raw line from the node), `wsjtx_status`,
/// `wsjtx_decode`, `wsjtx_clear`, `qso_logged` (WSJT-X logged a QSO), `qso_updated` (the
/// server changed a QSO), `psk_status` and `psk_report` (PSK Reporter), and `rig_state`.
#[utoipa::path(
    get,
    path = "/api/v1/events",
    responses((status = 200, description = "An event stream", content_type = "text/event-stream", body = String))
)]
async fn events(State(state): State<AppState>) -> impl IntoResponse {
    // Subscribe before reading the status, so a change in between is not missed.
    let receiver = state.events.subscribe();
    sse_stream(ServerEvent::ClusterStatus(state.cluster.status()), receiver)
}

/// Builds the server's router.
pub fn app(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/openapi.json", get(openapi))
        .route("/station", get(get_station).put(put_station))
        .route("/qsos", get(list_qsos).post(create_qso))
        .route("/qsos/summary", get(summarise_qsos))
        .route("/qsos/batch", axum::routing::post(batch_update_qsos))
        .route(
            "/qsos/{id}",
            get(get_qso).patch(update_qso).delete(delete_qso),
        )
        .route(
            "/adif/import",
            axum::routing::post(import_adif).layer(DefaultBodyLimit::max(MAX_IMPORT_BYTES)),
        )
        .route("/adif/export", get(export_adif))
        .route("/log/stations", get(list_logged_stations))
        .route(
            "/cluster/settings",
            get(get_cluster_settings).put(put_cluster_settings),
        )
        .route("/cluster/status", get(get_cluster_status))
        .route("/cluster/connect", axum::routing::post(cluster_connect))
        .route(
            "/cluster/disconnect",
            axum::routing::post(cluster_disconnect),
        )
        .route("/cluster/command", axum::routing::post(cluster_command))
        .route("/spots", get(list_spots))
        .route("/dxcc", get(get_dxcc_status))
        .route(
            "/dxcc/cty",
            axum::routing::put(put_dxcc_cty).layer(DefaultBodyLimit::max(MAX_CTY_BYTES)),
        )
        .route("/dxcc/lookup", get(lookup_dxcc))
        .route("/awards/map", get(get_award_map))
        .route("/awards/progress", get(get_award_progress))
        .route("/awards/progress/{award}", get(get_award_detail))
        .route("/solar", get(get_solar))
        .route("/aurora", get(get_aurora))
        .route("/drap", get(get_drap))
        .route("/ionosondes", get(get_ionosondes))
        .route("/forecast/muf", get(get_muf_forecast))
        .route("/forecast/path", get(get_path_forecast))
        .route("/forecast/coverage", get(get_coverage_forecast))
        .route("/prop/paths", get(get_prop_paths))
        .route(
            "/prop/settings",
            get(get_prop_settings).put(put_prop_settings),
        )
        .route("/prop/status", get(get_prop_status))
        .route("/prop/season", get(get_prop_season))
        .route("/dxped/status", get(get_dxped_status))
        .route(
            "/dxped/settings",
            get(get_dxped_settings).put(put_dxped_settings),
        )
        .route("/dxped/directory", get(get_dxped_directory))
        .route("/dxped/activity", get(get_dxped_activity))
        .route(
            "/dxped/manual/{call}",
            axum::routing::put(put_dxped_manual).delete(delete_dxped_manual),
        )
        .route("/dxped/refresh", axum::routing::post(refresh_dxped))
        .route("/stations/{call}/check", get(check_station))
        .route(
            "/wsjtx/settings",
            get(get_wsjtx_settings).put(put_wsjtx_settings),
        )
        .route("/wsjtx/status", get(get_wsjtx_status))
        .route("/wsjtx/decodes", get(get_wsjtx_decodes))
        .route("/wsjtx/call", axum::routing::post(call_in_wsjtx))
        .route("/wsjtx/halt", axum::routing::post(halt_wsjtx))
        .route("/wsjtx/configure", axum::routing::post(configure_wsjtx))
        .route("/qrz/settings", get(get_qrz_settings).put(put_qrz_settings))
        .route("/qrz/test", axum::routing::post(test_qrz))
        .route("/qrz/sync", get(get_qrz_sync).post(run_qrz_sync))
        .route("/qrz/sync/retry", axum::routing::post(retry_qrz_sync))
        .route("/qrz/jobs", get(get_qrz_jobs))
        .route("/qrz/automation", axum::routing::put(put_qrz_automation))
        .route("/qrz/country-fix", axum::routing::post(start_country_fix))
        .route(
            "/qrz/country-fix/cancel",
            axum::routing::post(cancel_country_fix),
        )
        .route(
            "/qrz/confirmations",
            axum::routing::post(download_qrz_confirmations),
        )
        .route("/lookup/{call}", get(lookup_callsign))
        .route(
            "/pskreporter/settings",
            get(get_pskreporter_settings).put(put_pskreporter_settings),
        )
        .route("/pskreporter/status", get(get_pskreporter_status))
        .route("/pskreporter/reports", get(list_psk_reports))
        .route("/rig/settings", get(get_rig_settings).put(put_rig_settings))
        .route(
            "/awards/settings",
            get(get_award_settings).put(put_award_settings),
        )
        .route(
            "/lotw/settings",
            get(get_lotw_settings).put(put_lotw_settings),
        )
        .route("/lotw/status", get(get_lotw_status))
        .route("/lotw/test", axum::routing::post(test_lotw))
        .route("/lotw/download", axum::routing::post(download_lotw))
        .route("/lotw/upload", axum::routing::post(upload_lotw))
        .route(
            "/eqsl/settings",
            get(get_eqsl_settings).put(put_eqsl_settings),
        )
        .route("/eqsl/status", get(get_eqsl_status))
        .route("/eqsl/test", axum::routing::post(test_eqsl))
        .route("/eqsl/download", axum::routing::post(download_eqsl))
        .route("/eqsl/upload", axum::routing::post(upload_eqsl))
        .route("/eqsl/retry", axum::routing::post(retry_eqsl))
        .route("/iota/status", get(get_iota_status))
        .route("/iota/update", axum::routing::post(update_iota))
        .route("/iota/directory", axum::routing::put(load_iota))
        .route("/iota/suggestions", get(iota_suggestions))
        .route("/iota/apply", axum::routing::post(apply_iota))
        .route("/iota/dismiss", axum::routing::post(dismiss_iota))
        .route("/iota/undismiss", axum::routing::post(undismiss_iota))
        .route(
            "/clublog/settings",
            get(get_clublog_settings).put(put_clublog_settings),
        )
        .route("/clublog/status", get(get_clublog_status))
        .route("/clublog/test", axum::routing::post(test_clublog))
        .route("/clublog/download", axum::routing::post(download_clublog))
        .route("/clublog/upload", axum::routing::post(upload_clublog))
        .route("/clublog/retry", axum::routing::post(retry_clublog))
        .route("/watchlist", get(get_watchlist).put(put_watchlist))
        .route("/equipment", get(get_equipment).put(put_equipment))
        .route(
            "/equipment/in-use",
            axum::routing::put(put_equipment_in_use),
        )
        .route("/rig/state", get(get_rig_state))
        .route("/rig/models", get(list_rig_models))
        .route("/rig/tune", axum::routing::post(tune_rig))
        .route("/rig/mode", axum::routing::post(set_rig_mode))
        .route("/rig/ptt", axum::routing::post(set_rig_ptt))
        .route("/rig/control", axum::routing::post(set_rig_control))
        .route("/rig/caps", get(get_rig_caps))
        .route("/rig/hamlib", get(get_hamlib))
        .route("/rig/hamlib/releases", get(list_hamlib_releases))
        .route("/rig/hamlib/install", axum::routing::post(install_hamlib))
        .route("/events", get(events));
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(|origin: &HeaderValue, _| {
            origin.to_str().is_ok_and(origin_allowed)
        }))
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::PATCH,
            axum::http::Method::DELETE,
        ])
        .allow_headers([header::CONTENT_TYPE])
        .expose_headers([header::CONTENT_DISPOSITION]);
    Router::new()
        .nest(API_PREFIX, api)
        .with_state(state)
        .layer(middleware::from_fn(check_origin))
        .layer(cors)
}

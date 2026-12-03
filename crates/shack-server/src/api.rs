//! HTTP API: routes, handlers, error mapping and the OpenAPI description.

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use shackcore::adif::ImportReport;
use shackcore::qso::{Qso, QsoData, QsoList};
use shackcore::station::{StationSettings, StationSettingsInput};
use shackcore::validate::Strictness;
use shackcore::{API_PREFIX, ErrorResponse, HealthResponse};
use utoipa::{IntoParams, OpenApi};

use crate::AppState;
use crate::store::{self, ImportError};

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
        get_qso,
        import_adif,
        export_adif
    ),
    components(schemas(
        HealthResponse,
        ErrorResponse,
        StationSettings,
        StationSettingsInput,
        QsoData,
        Qso,
        QsoList,
        ImportReport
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
    Internal,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, error) = match self {
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            Self::NotFound(m) => (StatusCode::NOT_FOUND, m),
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
    Ok(Json(store::put_station(&state.db, &input).await?))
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
    Ok((StatusCode::CREATED, Json(qso)))
}

/// Paging parameters for listing QSOs.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ListParams {
    /// Page size, 1 to 1000 (default 100).
    limit: Option<i64>,
    /// Number of QSOs to skip (default 0).
    offset: Option<i64>,
}

/// Lists QSOs, newest first.
#[utoipa::path(
    get,
    path = "/api/v1/qsos",
    params(ListParams),
    responses((status = 200, description = "A page of QSOs", body = QsoList))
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
    let (total, items) = store::list_qsos(&state.db, limit, offset).await?;
    Ok(Json(QsoList {
        total,
        limit,
        offset,
        items,
    }))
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

/// Imports an ADIF file. QSOs already in the log (same callsign, date, start time, band and
/// mode) are skipped. The response says what was imported, skipped and ignored.
#[utoipa::path(
    post,
    path = "/api/v1/adif/import",
    request_body(content = String, content_type = "text/plain", description = "The contents of an .adi file"),
    responses(
        (status = 200, description = "Import summary", body = ImportReport),
        (status = 400, description = "The file is not valid ADIF", body = ErrorResponse)
    )
)]
async fn import_adif(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Json<ImportReport>, ApiError> {
    match store::import_adif(&state.db, &body).await {
        Ok(report) => Ok(Json(report)),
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

/// Builds the server's router.
pub fn app(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/openapi.json", get(openapi))
        .route("/station", get(get_station).put(put_station))
        .route("/qsos", get(list_qsos).post(create_qso))
        .route("/qsos/{id}", get(get_qso))
        .route(
            "/adif/import",
            axum::routing::post(import_adif).layer(DefaultBodyLimit::max(MAX_IMPORT_BYTES)),
        )
        .route("/adif/export", get(export_adif));
    Router::new().nest(API_PREFIX, api).with_state(state)
}

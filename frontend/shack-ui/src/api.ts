import type { components } from "./schema";
import { spotsQuery, type SpotFilter } from "./spots";

export type Qso = components["schemas"]["Qso"];
export type QsoData = components["schemas"]["QsoData"];
export type QsoList = components["schemas"]["QsoList"];
export type StationSettings = components["schemas"]["StationSettings"];
export type StationSettingsInput = components["schemas"]["StationSettingsInput"];
export type ImportReport = components["schemas"]["ImportReport"];
export type HealthResponse = components["schemas"]["HealthResponse"];
export type ImportMode = components["schemas"]["ImportMode"];
export type ClusterSettings = components["schemas"]["ClusterSettings"];
export type ClusterStatus = components["schemas"]["ClusterStatus"];
export type ClusterState = components["schemas"]["ClusterState"];
export type ClusterLine = components["schemas"]["ClusterLine"];
export type Spot = components["schemas"]["Spot"];
export type SpotList = components["schemas"]["SpotList"];
export type Worked = components["schemas"]["Worked"];
export type SpotStatus = components["schemas"]["SpotStatus"];
export type DxccStatus = components["schemas"]["DxccStatus"];
export type Entity = components["schemas"]["Entity"];
export type WsjtxSettings = components["schemas"]["WsjtxSettings"];
export type WsjtxLink = components["schemas"]["WsjtxLink"];
export type WsjtxStatus = components["schemas"]["WsjtxStatus"];
export type WsjtxDecode = components["schemas"]["Decode"];
export type QsoLoggedEvent = components["schemas"]["QsoLoggedEvent"];
export type Heard = components["schemas"]["Heard"];
export type WatchEntry = components["schemas"]["WatchEntry"];
export type Equipment = components["schemas"]["Equipment"];
export type Radio = components["schemas"]["Radio"];
export type StationAntenna = components["schemas"]["StationAntenna"];
export type InUse = components["schemas"]["InUse"];
export type Antenna = components["schemas"]["Antenna"];
export type AntennaModel = components["schemas"]["AntennaModel"];
export type Ground = components["schemas"]["Ground"];
export type Radials = components["schemas"]["Radials"];
export type Polarisation = components["schemas"]["Polarisation"];
export type PathKind = components["schemas"]["PathKind"];
export type QrzJobsStatus = components["schemas"]["QrzJobsStatus"];
export type QrzAutomation = components["schemas"]["QrzAutomation"];
export type CountryFixStatus = components["schemas"]["CountryFixStatus"];
export type ConfirmationsStatus = components["schemas"]["ConfirmationsStatus"];
export type WsjtxHaltRequest = components["schemas"]["WsjtxHaltRequest"];
export type WsjtxCallResult = components["schemas"]["WsjtxCallResult"];
export type WsjtxConfigureRequest = components["schemas"]["WsjtxConfigureRequest"];
export type QrzSettings = components["schemas"]["QrzSettings"];
export type QrzSettingsInput = components["schemas"]["QrzSettingsInput"];
export type QrzTestResult = components["schemas"]["QrzTestResult"];
export type QrzSyncStatus = components["schemas"]["QrzSyncStatus"];
export type QrzSyncReport = components["schemas"]["QrzSyncReport"];
export type CallsignInfo = components["schemas"]["CallsignInfo"];
export type Position = components["schemas"]["Position"];
export type PositionSource = components["schemas"]["PositionSource"];
export type LoggedStation = components["schemas"]["LoggedStation"];
export type LoggedStationList = components["schemas"]["LoggedStationList"];
export type PskReporterSettings = components["schemas"]["PskReporterSettings"];
export type PskReporterStatus = components["schemas"]["PskReporterStatus"];
export type PskLinkState = components["schemas"]["PskLinkState"];
export type PskReport = components["schemas"]["PskReport"];
export type Dxpedition = components["schemas"]["Dxpedition"];
export type DxpedState = components["schemas"]["DxpedState"];
export type DxpedSettings = components["schemas"]["DxpedSettings"];
export type DxpedStatus = components["schemas"]["DxpedStatus"];
export type DxpedSourceStatus = components["schemas"]["SourceStatus"];
export type DxpedManualEntry = components["schemas"]["ManualEntry"];
export type DxpedActivity = components["schemas"]["DxpedActivity"];
export type DxpedActivityRow = components["schemas"]["ActivityRow"];
export type DxpedQuietCall = components["schemas"]["QuietCall"];
export type DxpedBandForecast = components["schemas"]["BandForecast"];
export type SightingSource = components["schemas"]["SightingSource"];
export type RigSettings = components["schemas"]["RigSettings"];
export type RigState = components["schemas"]["RigState"];
export type RigLink = components["schemas"]["RigLink"];
export type RigModel = components["schemas"]["RigModel"];
export type TuneRequest = components["schemas"]["TuneRequest"];
export type RigCaps = components["schemas"]["RigCaps"];
export type RigFeatures = components["schemas"]["RigFeatures"];
export type RigFuncFeature = components["schemas"]["FuncFeature"];
export type RigLevelFeature = components["schemas"]["LevelFeature"];
export type RigOffsetFeature = components["schemas"]["OffsetFeature"];
export type RigFmFeature = components["schemas"]["FmFeature"];
export type RigControlGroup = components["schemas"]["ControlGroup"];
export type RigSetting = components["schemas"]["RigSetting"];
export type RigControlRequest = components["schemas"]["ControlRequest"];
export type HamlibInfo = components["schemas"]["HamlibInfo"];
export type RigctldInfo = components["schemas"]["RigctldInfo"];
export type HamlibRelease = components["schemas"]["HamlibRelease"];
export type AwardSettings = components["schemas"]["AwardSettings"];
export type Award = AwardSettings["awards"][number];
export type Need = components["schemas"]["Need"];
export type Tier = components["schemas"]["Tier"];
export type AwardMap = components["schemas"]["AwardMap"];
export type WorkedSet = components["schemas"]["WorkedSet"];
export type IslandMark = components["schemas"]["IslandMark"];
export type StationCheck = components["schemas"]["StationCheck"];
export type StationHistory = components["schemas"]["StationHistory"];
export type BandSlots = components["schemas"]["BandSlots"];
export type SlotState = components["schemas"]["SlotState"];
export type PastQso = components["schemas"]["PastQso"];
export type SolarIndices = components["schemas"]["SolarIndices"];
export type AuroraMap = components["schemas"]["AuroraMap"];
export type DrapMap = components["schemas"]["DrapMap"];
export type Grid = components["schemas"]["Grid"];
export type Ionosonde = components["schemas"]["Ionosonde"];
export type IonosondeSet = components["schemas"]["IonosondeSet"];
export type MufMap = components["schemas"]["MufMap"];
export type PathForecast = components["schemas"]["PathForecast"];
export type PathOutlook = components["schemas"]["PathOutlook"];
export type BandOutlook = components["schemas"]["BandOutlook"];
export type GreylineWindow = components["schemas"]["GreylineWindow"];
export type CoverageMap = components["schemas"]["CoverageMap"];
export type ForecastMode = components["schemas"]["Mode"];
export type PropPath = components["schemas"]["PropPath"];
export type PathEnd = components["schemas"]["PathEnd"];
export type PathSource = components["schemas"]["PathSource"];
export type PropSettings = components["schemas"]["PropSettings"];
export type GlobalFeedStatus = components["schemas"]["GlobalFeedStatus"];
export type SeasonPoint = components["schemas"]["SeasonPoint"];
export type LogSummary = components["schemas"]["LogSummary"];
export type Count = components["schemas"]["Count"];
/** Fields of one QSO to change in a batch (field name to value; `null` clears it). */
export interface QsoChange {
  id: number;
  changes: Record<string, unknown>;
}
export type QsoBatchResult = Omit<components["schemas"]["QsoBatchResult"], "previous"> & { previous: QsoChange[] };
export type AwardProgress = components["schemas"]["AwardProgress"];
export type ProgressAward = components["schemas"]["ProgressAward"];
export type ProgressItem = components["schemas"]["ProgressItem"];
export type SlotCount = components["schemas"]["SlotCount"];
export type NewOne = components["schemas"]["NewOne"];
export type LotwSettings = components["schemas"]["LotwSettings"];
export type LotwSettingsInput = components["schemas"]["LotwSettingsInput"];
export type LotwStatus = components["schemas"]["LotwStatus"];
export type LotwTestResult = components["schemas"]["LotwTestResult"];
export type QslDownloadReport = components["schemas"]["QslDownloadReport"];
export type LotwDownloadReport = QslDownloadReport;
export type LotwUploadReport = components["schemas"]["LotwUploadReport"];
export type NewConfirmation = components["schemas"]["NewConfirmation"];
export type EqslSettings = components["schemas"]["EqslSettings"];
export type EqslSettingsInput = components["schemas"]["EqslSettingsInput"];
export type EqslStatus = components["schemas"]["EqslStatus"];
export type EqslTestResult = components["schemas"]["EqslTestResult"];
export type EqslUploadReport = components["schemas"]["EqslUploadReport"];
export type IotaStatus = components["schemas"]["IotaStatus"];
export type IotaSuggestion = components["schemas"]["IotaSuggestion"];
export type IotaCandidate = components["schemas"]["IotaCandidate"];
export type IotaStrength = components["schemas"]["IotaStrength"];
export type IotaChanged = components["schemas"]["IotaChanged"];
export type ClublogSettings = components["schemas"]["ClublogSettings"];
export type ClublogSettingsInput = components["schemas"]["ClublogSettingsInput"];
export type ClublogStatus = components["schemas"]["ClublogStatus"];
export type ClublogTestResult = components["schemas"]["ClublogTestResult"];
export type ClublogUploadReport = components["schemas"]["ClublogUploadReport"];

/** Which reported paths to fetch for the propagation layer. */
export interface PathFilter {
  bands?: readonly string[];
  /** How far back, 1 to 180 minutes (server default 30). */
  minutes?: number;
  sources?: readonly PathSource[];
  limit?: number;
}

/** The query string for reported paths. */
/** What the DXpeditions screen asks for. */
export interface DxpedActivityFilter {
  /** The window in minutes (1 to 180). */
  minutes?: number;
  bands?: readonly string[];
  /** Modes (`FT8`, `CW`) or groups (`cw`, `phone`, `digital`). */
  modes?: readonly string[];
  sources?: readonly SightingSource[];
  call?: string;
}

/** The query string for `/dxped/activity`. */
export function dxpedActivityQuery(filter: DxpedActivityFilter = {}): string {
  const q = new URLSearchParams();
  if (filter.minutes) q.set("minutes", String(filter.minutes));
  if (filter.bands?.length) q.set("bands", filter.bands.join(","));
  if (filter.modes?.length) q.set("modes", filter.modes.join(","));
  if (filter.sources?.length) q.set("sources", filter.sources.join(","));
  if (filter.call?.trim()) q.set("call", filter.call.trim().toUpperCase());
  const text = q.toString();
  return text ? `?${text}` : "";
}

export function pathsQuery(filter: PathFilter = {}): string {
  const p = new URLSearchParams();
  if (filter.bands?.length) p.set("bands", filter.bands.join(","));
  if (filter.minutes !== undefined) p.set("minutes", String(Math.round(filter.minutes)));
  if (filter.sources?.length) p.set("sources", filter.sources.join(","));
  if (filter.limit !== undefined) p.set("limit", String(filter.limit));
  const text = p.toString();
  return text ? `?${text}` : "";
}

/** Which QSOs to summarise when listing the stations in the log. */
export interface LoggedStationFilter {
  bands?: readonly string[];
  modes?: readonly string[];
  limit?: number;
}

/** Builds the query string for listing the stations in the log. */
export function loggedStationsQuery(filter: LoggedStationFilter = {}): string {
  const params = new URLSearchParams();
  if (filter.bands?.length) params.set("band", filter.bands.join(","));
  if (filter.modes?.length) params.set("mode", filter.modes.join(","));
  if (filter.limit !== undefined) params.set("limit", String(filter.limit));
  const text = params.toString();
  return text ? `?${text}` : "";
}

export interface ImportOptions {
  /** What to do with QSOs already in the log. The server defaults to `merge`. */
  mode?: ImportMode;
  /** Report what would happen without changing anything. */
  dryRun?: boolean;
  /** How many minutes apart two start times may be for the same QSO (server default 5). */
  timeToleranceMinutes?: number;
}

/** Builds the query string for an import request. */
export function importQuery(options: ImportOptions = {}): string {
  const params = new URLSearchParams();
  if (options.mode) params.set("mode", options.mode);
  if (options.dryRun) params.set("dry_run", "true");
  if (options.timeToleranceMinutes !== undefined) {
    params.set("time_tolerance_minutes", String(options.timeToleranceMinutes));
  }
  const text = params.toString();
  return text ? `?${text}` : "";
}

/** The address the Shack Server listens on by default (Phase 1: this computer only). */
export const DEFAULT_SERVER_URL = "http://127.0.0.1:8731";

/** An error from the server, or `status` 0 when the server could not be reached. */
export class ApiError extends Error {
  readonly status: number;

  constructor(status: number, message: string) {
    super(message);
    this.name = "ApiError";
    this.status = status;
  }
}

async function errorMessage(response: Response): Promise<string> {
  const text = await response.text().catch(() => "");
  try {
    const body = JSON.parse(text) as { error?: unknown };
    if (typeof body.error === "string") return body.error;
  } catch {
    // Not JSON; fall through to the raw text.
  }
  return text.trim() || `${response.status} ${response.statusText}`.trim();
}

export interface ExportedAdif {
  text: string;
  filename: string;
}

/** Creates a client for the Shack Server at `baseUrl`. */
export function createApi(baseUrl: string, fetchImpl?: typeof fetch) {
  const root = `${baseUrl.replace(/\/+$/, "")}/api/v1`;

  async function request(path: string, init?: RequestInit): Promise<Response> {
    const doFetch = fetchImpl ?? globalThis.fetch.bind(globalThis);
    let response: Response;
    try {
      response = await doFetch(`${root}${path}`, init);
    } catch {
      throw new ApiError(0, `Cannot reach the Shack Server at ${baseUrl}. Is it running?`);
    }
    if (!response.ok) throw new ApiError(response.status, await errorMessage(response));
    return response;
  }

  async function json<T>(path: string, init?: RequestInit): Promise<T> {
    return (await request(path, init)).json() as Promise<T>;
  }

  function sendJson(method: "POST" | "PUT" | "PATCH", body: unknown): RequestInit {
    return { method, headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) };
  }

  return {
    health: () => json<HealthResponse>("/health"),

    /** Returns `null` if the station settings have not been set yet. */
    async getStation(): Promise<StationSettings | null> {
      try {
        return await json<StationSettings>("/station");
      } catch (e) {
        if (e instanceof ApiError && e.status === 404) return null;
        throw e;
      }
    },
    putStation: (settings: StationSettingsInput) =>
      json<StationSettings>("/station", sendJson("PUT", settings)),

    createQso: (qso: QsoData) => json<Qso>("/qsos", sendJson("POST", qso)),
    /** A page of the log, newest first, optionally filtered. */
    listQsos: (limit = 100, offset = 0, filter: QsoFilter = {}) =>
      json<QsoList>(`/qsos${qsoQuery(filter, limit, offset)}`),
    /** Totals for the QSOs a filter selects (paging and order are ignored). */
    summariseQsos: (filter: QsoFilter = {}) =>
      json<LogSummary>(`/qsos/summary${qsoQuery(filter, 1, 0)}`),
    /** Changes confirmation fields of many QSOs at once; `previous` in the reply undoes it. */
    batchUpdateQsos: (items: QsoChange[]) =>
      json<QsoBatchResult>("/qsos/batch", sendJson("POST", { items })),
    getQso: (id: number) => json<Qso>(`/qsos/${id}`),
    /** Changes only the fields given; a field set to `null` is cleared. */
    updateQso: (id: number, changes: Partial<Record<keyof QsoData, unknown>>) =>
      json<Qso>(`/qsos/${id}`, sendJson("PATCH", changes)),
    async deleteQso(id: number): Promise<void> {
      await request(`/qsos/${id}`, { method: "DELETE" });
    },

    /** Sends the raw bytes of an `.adi` file, so non-UTF-8 files survive intact. */
    importAdif: (file: ArrayBuffer | Blob | string, options?: ImportOptions) =>
      json<ImportReport>(`/adif/import${importQuery(options)}`, {
        method: "POST",
        headers: { "Content-Type": "text/plain" },
        body: file,
      }),

    getClusterSettings: () => json<ClusterSettings>("/cluster/settings"),
    putClusterSettings: (settings: ClusterSettings) =>
      json<ClusterSettings>("/cluster/settings", sendJson("PUT", settings)),
    getClusterStatus: () => json<ClusterStatus>("/cluster/status"),
    clusterConnect: () => json<ClusterStatus>("/cluster/connect", { method: "POST" }),
    clusterDisconnect: () => json<ClusterStatus>("/cluster/disconnect", { method: "POST" }),
    /** Sends a command such as `sh/dx 10` to the node. Its reply arrives as raw lines. */
    async clusterCommand(command: string): Promise<void> {
      await request("/cluster/command", sendJson("POST", { command }));
    },
    listSpots: (filter?: SpotFilter) => json<SpotList>(`/spots${spotsQuery(filter)}`),
    getDxccStatus: () => json<DxccStatus>("/dxcc"),
    listLoggedStations: (filter?: LoggedStationFilter) =>
      json<LoggedStationList>(`/log/stations${loggedStationsQuery(filter)}`),
    getWsjtxSettings: () => json<WsjtxSettings>("/wsjtx/settings"),
    putWsjtxSettings: (settings: WsjtxSettings) =>
      json<WsjtxSettings>("/wsjtx/settings", sendJson("PUT", settings)),
    getWsjtxStatus: () => json<WsjtxLink>("/wsjtx/status"),
    /** Recent decodes, newest first. */
    getWsjtxDecodes: () => json<WsjtxDecode[]>("/wsjtx/decodes"),
    getQrzSettings: () => json<QrzSettings>("/qrz/settings"),
    putQrzSettings: (settings: QrzSettingsInput) =>
      json<QrzSettings>("/qrz/settings", sendJson("PUT", settings)),
    testQrz: () => json<QrzTestResult>("/qrz/test", { method: "POST" }),
    /** What QRZ knows about a callsign (saved answers are used for 30 days unless `refresh`). */
    lookupCallsign: (call: string, refresh = false) =>
      json<CallsignInfo>(`/lookup/${encodeURIComponent(call)}${refresh ? "?refresh=true" : ""}`),
    getQrzSync: () => json<QrzSyncStatus>("/qrz/sync"),
    runQrzSync: () => json<QrzSyncReport>("/qrz/sync", { method: "POST" }),
    retryQrzSync: () => json<QrzSyncStatus>("/qrz/sync/retry", { method: "POST" }),
    /** What the background QRZ work is doing. */
    getQrzJobs: () => json<QrzJobsStatus>("/qrz/jobs"),
    putQrzAutomation: (automation: QrzAutomation) =>
      json<QrzAutomation>("/qrz/automation", sendJson("PUT", automation)),
    /** Starts correcting countries taken from QSL addresses; follow it with `getQrzJobs`. */
    startCountryFix: () => json<CountryFixStatus>("/qrz/country-fix", { method: "POST" }),
    cancelCountryFix: () => json<CountryFixStatus>("/qrz/country-fix/cancel", { method: "POST" }),
    /** Downloads confirmations from the QRZ logbook now; follow it with `getQrzJobs`. */
    downloadQrzConfirmations: () => json<ConfirmationsStatus>("/qrz/confirmations", { method: "POST" }),
    /** Asks WSJT-X (or WS, JTDX…) to call a station it has decoded. */
    getPskReporterSettings: () => json<PskReporterSettings>("/pskreporter/settings"),
    putPskReporterSettings: (settings: PskReporterSettings) =>
      json<PskReporterSettings>("/pskreporter/settings", sendJson("PUT", settings)),
    getPskReporterStatus: () => json<PskReporterStatus>("/pskreporter/status"),
    /** Reports of this station from the last `minutes` (1 to 120), newest first. */
    getPskReports: (minutes = 30) =>
      json<PskReport[]>(`/pskreporter/reports?max_age_minutes=${Math.round(minutes)}`),
    /** The latest sun and geomagnetic indices from NOAA SWPC. */
    getSolar: () => json<SolarIndices>("/solar"),
    getAurora: () => json<AuroraMap>("/aurora"),
    /** NOAA's D-region absorption map (D-RAP). */
    getDrap: () => json<DrapMap>("/drap"),
    /** The latest reading from each ionosonde. */
    getIonosondes: () => json<IonosondeSet>("/ionosondes"),
    /** The MUF(3000) map from the built-in model, `hours` (0 to 24) ahead. */
    getMufForecast: (hours = 0) => json<MufMap>(`/forecast/muf?hours=${Math.round(hours)}`),
    /** A path's prospects through a UTC day (`date`, today when absent), from the station
     *  (or `from`) to `to`. */
    getPathForecast: (
      to: { lat: number; lon: number },
      opts: { mode?: ForecastMode; date?: string; from?: { lat: number; lon: number } } = {},
    ) => {
      const q = new URLSearchParams({ lat: to.lat.toFixed(3), lon: to.lon.toFixed(3) });
      if (opts.mode) q.set("mode", opts.mode);
      if (opts.date) q.set("date", opts.date);
      if (opts.from) {
        q.set("from_lat", opts.from.lat.toFixed(3));
        q.set("from_lon", opts.from.lon.toFixed(3));
      }
      return json<PathForecast>(`/forecast/path?${q}`);
    },
    /** The chance of a usable signal on a band from the station to everywhere. */
    getCoverage: (band: string, mode: ForecastMode = "ssb", hours = 0) =>
      json<CoverageMap>(`/forecast/coverage?band=${encodeURIComponent(band)}&mode=${mode}&hours=${Math.round(hours)}`),
    /** Stations reported hearing each other, newest first. */
    getPropPaths: (filter?: PathFilter) => json<PropPath[]>(`/prop/paths${pathsQuery(filter)}`),
    getPropSettings: () => json<PropSettings>("/prop/settings"),
    /** DXpeditions: the module's state, its sources and the calls followed. */
    getDxpedStatus: () => json<DxpedStatus>("/dxped/status"),
    getDxpedSettings: () => json<DxpedSettings>("/dxped/settings"),
    putDxpedSettings: (settings: DxpedSettings) =>
      json<DxpedSettings>("/dxped/settings", sendJson("PUT", settings)),
    /** Every operation known: on now first, then upcoming. */
    getDxpedDirectory: () => json<Dxpedition[]>("/dxped/directory"),
    /** The followed DXpeditions reported within a window, with a forecast for each row. */
    getDxpedActivity: (filter?: DxpedActivityFilter) =>
      json<DxpedActivity>(`/dxped/activity${dxpedActivityQuery(filter)}`),
    /** Adds a call by hand, or changes or hides one. */
    putDxpedManual: (entry: DxpedManualEntry) =>
      json<DxpedManualEntry>(`/dxped/manual/${encodeURIComponent(entry.call)}`, sendJson("PUT", entry)),
    async deleteDxpedManual(call: string): Promise<void> {
      await request(`/dxped/manual/${encodeURIComponent(call)}`, { method: "DELETE" });
    },
    /** Fetches NG3K's and Club Log's lists again now. */
    async refreshDxped(): Promise<void> {
      await request("/dxped/refresh", { method: "POST" });
    },
    putPropSettings: (settings: PropSettings) =>
      json<PropSettings>("/prop/settings", sendJson("PUT", settings)),
    /** How the worldwide PSK Reporter feed is doing. */
    getPropStatus: () => json<GlobalFeedStatus>("/prop/status"),
    /** Where the log worked at this time of day and season in past years, by band. */
    getPropSeason: (bands: readonly string[] = []) =>
      json<SeasonPoint[]>(`/prop/season${bands.length ? `?bands=${bands.join(",")}` : ""}`),
    getAwardSettings: () => json<AwardSettings>("/awards/settings"),
    /** What the log has worked and confirmed, award by award, on one band and mode (empty for
     *  all). `mode` is `cw`, `phone`, `digital` or a mode as logged. */
    getAwardMap: (band = "", mode = "") => {
      const q = new URLSearchParams();
      if (band) q.set("band", band);
      if (mode) q.set("mode", mode);
      const qs = q.toString();
      return json<AwardMap>(`/awards/map${qs ? `?${qs}` : ""}`);
    },
    /** A callsign against the log: what it would add on this band and mode, its entity's
     *  slots, and earlier QSOs with it. */
    checkStation: (call: string, band = "", mode = "", grid = "") => {
      const q = new URLSearchParams();
      if (band) q.set("band", band);
      if (mode) q.set("mode", mode);
      if (grid) q.set("grid", grid);
      const qs = q.toString();
      return json<StationCheck>(`/stations/${encodeURIComponent(call)}/check${qs ? `?${qs}` : ""}`);
    },
    /** The watch list: callsigns and patterns whose spots and decodes are marked. */
    getWatchlist: () => json<WatchEntry[]>("/watchlist"),
    /** Replaces the watch list; returns it as saved (tidied, unusable entries dropped). */
    putWatchlist: (entries: WatchEntry[]) => json<WatchEntry[]>("/watchlist", sendJson("PUT", entries)),
    /** The station's radios and antennas, what is in use, and what forecasts assume of the
     *  station at the other end. */
    getEquipment: () => json<Equipment>("/equipment"),
    /** Replaces the equipment; returns it as saved. Every problem comes back in one error. */
    putEquipment: (equipment: Equipment) => json<Equipment>("/equipment", sendJson("PUT", equipment)),
    /** Sets the radio, power and (for the bands given) antenna in use. */
    putEquipmentInUse: (inUse: Partial<InUse>) =>
      json<Equipment>("/equipment/in-use", sendJson("PUT", inUse)),
    putAwardSettings: (settings: AwardSettings) =>
      json<AwardSettings>("/awards/settings", sendJson("PUT", settings)),
    getRigSettings: () => json<RigSettings>("/rig/settings"),
    putRigSettings: (settings: RigSettings) => json<RigSettings>("/rig/settings", sendJson("PUT", settings)),
    getRigState: () => json<RigState>("/rig/state"),
    getRigModels: () => json<RigModel[]>("/rig/models"),
    /** Tunes the radio; `mode` is a log mode (SSB, CW, FT8) the server turns into a rig mode. */
    tuneRig: (request: TuneRequest) => json<RigState>("/rig/tune", sendJson("POST", request)),
    setRigMode: (rigMode: string, passbandHz = 0) =>
      json<RigState>("/rig/mode", sendJson("POST", { rig_mode: rigMode, passband_hz: passbandHz })),
    /** Keys the radio for three seconds (repeat while held), or unkeys it. */
    setRigPtt: (on: boolean) => json<RigState>("/rig/ptt", sendJson("POST", { on })),
    /** Changes one of the radio's controls (`split`, `rit`, `func.NB`, `level.PREAMP`…) or
     *  its band (`{ id: "band", text: "20m" }`). */
    setRigControl: (id: string, value: number | null = null, text: string | null = null) =>
      json<RigState>("/rig/control", sendJson("POST", { id, value, text } satisfies RigControlRequest)),
    /** What the connected radio can do, as Hamlib describes it. */
    getRigCaps: () => json<RigCaps>("/rig/caps"),
    /** The Hamlib rigctld programs on this computer, and the one in use. */
    getHamlib: () => json<HamlibInfo>("/rig/hamlib"),
    /** Hamlib's releases, with the build for this computer where there is one. */
    getHamlibReleases: () => json<HamlibRelease[]>("/rig/hamlib/releases"),
    /** Downloads and installs a Hamlib release, and switches the radio to its rigctld. */
    installHamlib: (version: string) => json<HamlibInfo>("/rig/hamlib/install", sendJson("POST", { version })),
    callInWsjtx: (call: string) => json<WsjtxCallResult>("/wsjtx/call", sendJson("POST", { call })),
    /** Asks WSJT-X to stop transmitting: at once, or after the current transmission. */
    async haltWsjtx(afterThisOne = false): Promise<void> {
      const body: WsjtxHaltRequest = { after_this_one: afterThisOne };
      await request("/wsjtx/halt", sendJson("POST", body));
    },
    /** Sets WSJT-X up to work a station: mode, DX call and grid, Rx frequency. */
    async configureWsjtx(c: WsjtxConfigureRequest): Promise<void> {
      await request("/wsjtx/configure", sendJson("POST", c));
    },
    /** Loads the text of a Country Files `cty.dat` so spots get a country and ATNO status. */
    putDxccCty: (text: string) =>
      json<DxccStatus>("/dxcc/cty", {
        method: "PUT",
        headers: { "Content-Type": "text/plain" },
        body: text,
      }),

    /** One summary per award; `band` and `mode` narrow it as for the map. */
    getAwardProgress: (band?: string, mode?: string) =>
      json<AwardProgress[]>(`/awards/progress${bandModeQuery(band, mode)}`),
    /** One award with every target listed. */
    getAwardDetail: (award: ProgressAward, band?: string, mode?: string) =>
      json<AwardProgress>(`/awards/progress/${award}${bandModeQuery(band, mode)}`),

    getLotwStatus: () => json<LotwStatus>("/lotw/status"),
    putLotwSettings: (settings: LotwSettingsInput) =>
      json<LotwSettings>("/lotw/settings", sendJson("PUT", settings)),
    testLotw: () => json<LotwTestResult>("/lotw/test", { method: "POST" }),
    /** Downloads confirmations since the last download, or all of them with `full`. */
    downloadLotw: (full = false) =>
      json<LotwDownloadReport>(`/lotw/download${full ? "?full=true" : ""}`, { method: "POST" }),
    uploadLotw: () => json<LotwUploadReport>("/lotw/upload", { method: "POST" }),

    getEqslStatus: () => json<EqslStatus>("/eqsl/status"),
    putEqslSettings: (settings: EqslSettingsInput) =>
      json<EqslSettings>("/eqsl/settings", sendJson("PUT", settings)),
    testEqsl: () => json<EqslTestResult>("/eqsl/test", { method: "POST" }),
    /** Downloads the eQSLs received since the last download, or the whole inbox with `full`. */
    downloadEqsl: (full = false) =>
      json<QslDownloadReport>(`/eqsl/download${full ? "?full=true" : ""}`, { method: "POST" }),
    uploadEqsl: () => json<EqslUploadReport>("/eqsl/upload", { method: "POST" }),
    getIotaStatus: () => json<IotaStatus>("/iota/status"),
    /** Downloads the IOTA directory from the IOTA programme's website. */
    updateIota: () => json<IotaStatus>("/iota/update", { method: "POST" }),
    /** Loads the IOTA directory from the text of files downloaded by hand. */
    loadIota: (groups: string, oneIota: string) =>
      json<IotaStatus>("/iota/directory", sendJson("PUT", { groups, one_iota: oneIota })),
    getIotaSuggestions: () => json<IotaSuggestion[]>("/iota/suggestions"),
    applyIota: (items: { qso_id: number; refno: string }[]) =>
      json<IotaChanged>("/iota/apply", sendJson("POST", { items })),
    dismissIota: (qsoIds: number[], undo = false) =>
      json<IotaChanged>("/iota/dismiss", sendJson("POST", { qso_ids: qsoIds, undo })),
    undismissIota: () => json<IotaChanged>("/iota/undismiss", { method: "POST" }),

    getClublogStatus: () => json<ClublogStatus>("/clublog/status"),
    putClublogSettings: (settings: ClublogSettingsInput) =>
      json<ClublogSettings>("/clublog/settings", sendJson("PUT", settings)),
    testClublog: () => json<ClublogTestResult>("/clublog/test", { method: "POST" }),
    /** Downloads the matches found since the last download, or all of them with `full`. */
    downloadClublog: (full = false) =>
      json<QslDownloadReport>(`/clublog/download${full ? "?full=true" : ""}`, { method: "POST" }),
    uploadClublog: () => json<ClublogUploadReport>("/clublog/upload", { method: "POST" }),
    /** Forgets which QSOs Club Log refused, so the next upload tries them again. */
    async retryClublog(): Promise<void> {
      await request("/clublog/retry", { method: "POST" });
    },

    /** Forgets which QSOs eQSL refused, so the next upload tries them again. */
    async retryEqsl(): Promise<void> {
      await request("/eqsl/retry", { method: "POST" });
    },

    async exportAdif(): Promise<ExportedAdif> {
      const response = await request("/adif/export");
      const disposition = response.headers.get("content-disposition") ?? "";
      const filename = /filename="?([^";]+)"?/.exec(disposition)?.[1] ?? "shack-suite.adi";
      return { text: await response.text(), filename };
    },
  };
}

export type Api = ReturnType<typeof createApi>;

/** Which QSOs to list. Empty values don't restrict. */
export interface QsoFilter {
  /** A callsign, or a pattern with `*` and `?`; without wildcards it matches the start. */
  call?: string;
  bands?: readonly string[];
  /** Matched against the mode or the submode. */
  modes?: readonly string[];
  /** `YYYY-MM-DD`, inclusive. */
  from?: string;
  to?: string;
  /** Text the country contains. */
  country?: string;
  /** Only confirmed, or only unconfirmed, QSOs. */
  confirmed?: boolean | null;
  /** Text to find in the callsign, name, QTH, grid, state, comment, notes or a reference. */
  text?: string;
  /** Confirmation conditions, all of which must hold: `lotw:rcvd`, `card:to_send`... */
  qsl?: readonly QslCondition[];
  /** Sources that count for `confirmed`; the award settings' when absent. */
  confirmBy?: readonly QslService[];
  /** Only QSOs that would be a new confirmation: of their country (`entity`), or of their
   *  country on their band (`band`). */
  need?: "entity" | "band" | null;
  /** Order: newest first by default. */
  sort?: QsoSort;
  /** `asc` for ascending. */
  dir?: "asc" | "desc";
}

/** A confirmation service, as the log filter names it. */
export type QslService = "card" | "lotw" | "eqsl" | "qrz" | "clublog";
/** Where a QSO stands with a service. */
export type QslState = "not_sent" | "sent" | "to_send" | "rcvd" | "not_rcvd" | "requested" | "not_asked";
export type QslCondition = `${QslService}:${QslState}`;
export type QsoSort = "date" | "call" | "band" | "mode" | "country" | "freq" | "name" | "grid";

function bandModeQuery(band?: string, mode?: string): string {
  const p = new URLSearchParams();
  if (band) p.set("band", band);
  if (mode) p.set("mode", mode);
  const text = p.toString();
  return text ? `?${text}` : "";
}

/** The query string for listing QSOs. */
export function qsoQuery(filter: QsoFilter, limit: number, offset: number): string {
  const p = new URLSearchParams({ limit: String(limit), offset: String(offset) });
  const text = (key: string, v: string | undefined) => {
    if (v?.trim()) p.set(key, v.trim());
  };
  text("call", filter.call?.toUpperCase());
  if (filter.bands?.length) p.set("band", filter.bands.join(","));
  if (filter.modes?.length) p.set("mode", filter.modes.join(","));
  text("from", filter.from);
  text("to", filter.to);
  text("country", filter.country);
  if (filter.confirmed === true || filter.confirmed === false) p.set("confirmed", String(filter.confirmed));
  text("q", filter.text);
  if (filter.qsl?.length) p.set("qsl", filter.qsl.join(","));
  if (filter.confirmBy) p.set("confirm_by", filter.confirmBy.join(","));
  if (filter.need) p.set("need", filter.need);
  if (filter.sort && filter.sort !== "date") p.set("sort", filter.sort);
  if (filter.dir === "asc") p.set("dir", "asc");
  return `?${p.toString()}`;
}

/** Whether a QSO filter restricts anything. */
export function qsoFilterActive(filter: QsoFilter): boolean {
  const { sort: _sort, dir: _dir, confirmBy, ...rest } = filter;
  const selecting = rest.confirmed === true || rest.confirmed === false ? { ...rest, confirmBy } : rest;
  return qsoQuery(selecting, 1, 0) !== "?limit=1&offset=0";
}

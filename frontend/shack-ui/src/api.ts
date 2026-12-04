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
export type WsjtxCallResult = components["schemas"]["WsjtxCallResult"];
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
export type RigSettings = components["schemas"]["RigSettings"];
export type RigState = components["schemas"]["RigState"];
export type RigLink = components["schemas"]["RigLink"];
export type RigModel = components["schemas"]["RigModel"];
export type TuneRequest = components["schemas"]["TuneRequest"];
export type AwardSettings = components["schemas"]["AwardSettings"];
export type Award = AwardSettings["awards"][number];
export type Need = components["schemas"]["Need"];
export type Tier = components["schemas"]["Tier"];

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
    listQsos: (limit = 100, offset = 0) =>
      json<QsoList>(`/qsos?limit=${limit}&offset=${offset}`),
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
    /** Asks WSJT-X (or WS, JTDX…) to call a station it has decoded. */
    getPskReporterSettings: () => json<PskReporterSettings>("/pskreporter/settings"),
    putPskReporterSettings: (settings: PskReporterSettings) =>
      json<PskReporterSettings>("/pskreporter/settings", sendJson("PUT", settings)),
    getPskReporterStatus: () => json<PskReporterStatus>("/pskreporter/status"),
    /** Reports of this station from the last `minutes` (1 to 120), newest first. */
    getPskReports: (minutes = 30) =>
      json<PskReport[]>(`/pskreporter/reports?max_age_minutes=${Math.round(minutes)}`),
    getAwardSettings: () => json<AwardSettings>("/awards/settings"),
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
    callInWsjtx: (call: string) => json<WsjtxCallResult>("/wsjtx/call", sendJson("POST", { call })),
    /** Loads the text of a Country Files `cty.dat` so spots get a country and ATNO status. */
    putDxccCty: (text: string) =>
      json<DxccStatus>("/dxcc/cty", {
        method: "PUT",
        headers: { "Content-Type": "text/plain" },
        body: text,
      }),

    async exportAdif(): Promise<ExportedAdif> {
      const response = await request("/adif/export");
      const disposition = response.headers.get("content-disposition") ?? "";
      const filename = /filename="?([^";]+)"?/.exec(disposition)?.[1] ?? "shack-suite.adi";
      return { text: await response.text(), filename };
    },
  };
}

export type Api = ReturnType<typeof createApi>;

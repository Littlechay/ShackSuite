import type { components } from "./schema";

export type Qso = components["schemas"]["Qso"];
export type QsoData = components["schemas"]["QsoData"];
export type QsoList = components["schemas"]["QsoList"];
export type StationSettings = components["schemas"]["StationSettings"];
export type StationSettingsInput = components["schemas"]["StationSettingsInput"];
export type ImportReport = components["schemas"]["ImportReport"];
export type HealthResponse = components["schemas"]["HealthResponse"];
export type ImportMode = components["schemas"]["ImportMode"];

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

  function sendJson(method: "POST" | "PUT", body: unknown): RequestInit {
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

    /** Sends the raw bytes of an `.adi` file, so non-UTF-8 files survive intact. */
    importAdif: (file: ArrayBuffer | Blob | string, options?: ImportOptions) =>
      json<ImportReport>(`/adif/import${importQuery(options)}`, {
        method: "POST",
        headers: { "Content-Type": "text/plain" },
        body: file,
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

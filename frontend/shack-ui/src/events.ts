import type {
  AuroraMap,
  Equipment,
  ClusterLine,
  DrapMap,
  IonosondeSet,
  MufMap,
  ClusterStatus,
  PskReport,
  PskReporterStatus,
  QsoLoggedEvent,
  RigState,
  SolarIndices,
  Spot,
  WsjtxDecode,
  WsjtxLink,
} from "./api";

export interface EventHandlers {
  onStatus?: (status: ClusterStatus) => void;
  onSpot?: (spot: Spot) => void;
  onLine?: (line: ClusterLine) => void;
  onWsjtxStatus?: (link: WsjtxLink) => void;
  onWsjtxDecode?: (decode: WsjtxDecode) => void;
  /** WSJT-X cleared its decode window. */
  onWsjtxClear?: () => void;
  /** WSJT-X logged a QSO and the server has recorded it. */
  onQsoLogged?: (event: QsoLoggedEvent) => void;
  /** The server changed a QSO by itself, such as filling in details from QRZ.com. */
  onQsoUpdated?: (event: { id: number }) => void;
  /** The server changed many QSOs at once (confirmations, a country fix): reload the log. */
  onLogChanged?: () => void;
  /** The station's equipment, or what is in use, changed. */
  onEquipment?: (equipment: Equipment) => void;
  /** The link to PSK Reporter's live feed changed. */
  onPskStatus?: (status: PskReporterStatus) => void;
  /** A station reported hearing this one. */
  onPskReport?: (report: PskReport) => void;
  /** The radio's frequency, mode, PTT or link changed. */
  onRigState?: (state: RigState) => void;
  /** New sun and geomagnetic indices arrived from NOAA. */
  onSolar?: (indices: SolarIndices) => void;
  /** A new aurora forecast arrived from NOAA. */
  onAurora?: (map: AuroraMap) => void;
  /** A new D-region absorption map arrived from NOAA. */
  onDrap?: (map: DrapMap) => void;
  /** New ionosonde readings arrived. */
  onIonosondes?: (set: IonosondeSet) => void;
  /** The server worked out the MUF map for now again. */
  onMuf?: (map: MufMap) => void;
  /** New DXpedition reports, or a change in who is followed: ask again for the window. */
  onDxpedChanged?: () => void;
  /** The stream opened (or reopened after a break). */
  onOpen?: () => void;
  /** The stream broke. The browser retries by itself. */
  onError?: () => void;
}

type EventSourceLike = {
  addEventListener(name: string, listener: (event: MessageEvent<string>) => void): void;
  close(): void;
  onopen: ((event: Event) => void) | null;
  onerror: ((event: Event) => void) | null;
};
type EventSourceConstructor = new (url: string) => EventSourceLike;

/** Listens to the server's live event stream. Returns a function that stops listening. */
export function subscribeEvents(
  baseUrl: string,
  handlers: EventHandlers,
  EventSourceImpl: EventSourceConstructor = globalThis.EventSource as unknown as EventSourceConstructor,
): () => void {
  const source = new EventSourceImpl(`${baseUrl.replace(/\/+$/, "")}/api/v1/events`);

  function listen<T>(name: string, handler: ((value: T) => void) | undefined) {
    if (!handler) return;
    source.addEventListener(name, (event) => {
      try {
        handler(JSON.parse(event.data) as T);
      } catch {
        // A malformed event is ignored rather than breaking the stream.
      }
    });
  }
  listen<ClusterStatus>("cluster_status", handlers.onStatus);
  listen<Spot>("spot", handlers.onSpot);
  listen<ClusterLine>("cluster_line", handlers.onLine);
  listen<WsjtxLink>("wsjtx_status", handlers.onWsjtxStatus);
  listen<WsjtxDecode>("wsjtx_decode", handlers.onWsjtxDecode);
  listen<unknown>("wsjtx_clear", handlers.onWsjtxClear ? () => handlers.onWsjtxClear?.() : undefined);
  listen<QsoLoggedEvent>("qso_logged", handlers.onQsoLogged);
  listen<{ id: number }>("qso_updated", handlers.onQsoUpdated);
  listen<unknown>("log_changed", handlers.onLogChanged ? () => handlers.onLogChanged?.() : undefined);
  listen<PskReporterStatus>("psk_status", handlers.onPskStatus);
  listen<Equipment>("equipment_changed", handlers.onEquipment);
  listen<PskReport>("psk_report", handlers.onPskReport);
  listen<SolarIndices>("solar", handlers.onSolar);
  listen<AuroraMap>("aurora", handlers.onAurora);
  listen<DrapMap>("drap", handlers.onDrap);
  listen<IonosondeSet>("ionosondes", handlers.onIonosondes);
  listen<MufMap>("muf", handlers.onMuf);
  listen<RigState>("rig_state", handlers.onRigState);
  listen<Record<string, never>>("dxped_changed", handlers.onDxpedChanged ? () => handlers.onDxpedChanged?.() : undefined);
  source.onopen = () => handlers.onOpen?.();
  source.onerror = () => handlers.onError?.();
  return () => source.close();
}

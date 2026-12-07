/** A well-known DX cluster node, offered in the node settings so nobody has to hunt for an
 *  address. Every node shares spots with the others, so any of them sees the whole world's
 *  spots; the choice is about reliability and the node's own features. */
export interface ClusterNode {
  /** The node's callsign, as it names itself. */
  call: string;
  host: string;
  port: number;
  /** Where it is and what runs it, in a few words. */
  about: string;
}

/** Busy, long-running nodes, in the order they are offered. */
export const CLUSTER_NODES: readonly ClusterNode[] = [
  { call: "VE7CC", host: "ve7cc.net", port: 23, about: "Canada · CC Cluster, with skimmer spots" },
  { call: "W3LPL", host: "dxc.w3lpl.net", port: 7373, about: "USA · AR-Cluster, with skimmer spots" },
  { call: "NC7J", host: "dxc.nc7j.com", port: 7300, about: "USA · AR-Cluster" },
  { call: "WA9PIE-2", host: "dxc.wa9pie.net", port: 8000, about: "USA · AR-Cluster, high volume" },
  { call: "S50CLX", host: "s50clx.infrax.si", port: 41112, about: "Slovenia · DX Spider, with skimmer spots" },
  { call: "9M2PJU-2", host: "9m2pju.hamradio.my", port: 7300, about: "Malaysia · DX Spider" },
];

/** The listed node at this address, if it is one (the host is compared without case). */
export function findClusterNode(host: string, port: number | string): ClusterNode | undefined {
  const h = host.trim().toLowerCase();
  const p = Number(port);
  return CLUSTER_NODES.find((n) => n.host.toLowerCase() === h && n.port === p);
}

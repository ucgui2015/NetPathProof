// Feature points and pricing. A check code costs the sum of the feature points it uses.
// The point values below are placeholders; real prices are an open product decision.

import type { Config, TaskKind } from "./config.ts";

export type FeaturePoint = "basic" | "route" | "http" | "transfer" | "keepalive";

export const FEATURE_OF: Record<TaskKind, FeaturePoint> = {
  dns: "basic",
  tcp: "basic",
  tls: "basic",
  ping: "basic",
  trace: "route",
  http: "http",
  transfer: "transfer",
  keepalive: "keepalive",
};

/** Feature points that only work when the service provider runs a probe endpoint. */
export const NEEDS_ENDPOINT: ReadonlySet<FeaturePoint> = new Set(["transfer", "keepalive"]);

export const PLACEHOLDER_POINTS: Record<FeaturePoint, number> = {
  basic: 1,
  route: 1,
  http: 1,
  transfer: 2,
  keepalive: 2,
};

export function featurePoints(config: Config): FeaturePoint[] {
  return [...new Set(config.tasks.map((t) => FEATURE_OF[t.kind]))].sort();
}

export function price(config: Config, table: Record<FeaturePoint, number> = PLACEHOLDER_POINTS): number {
  return featurePoints(config).reduce((sum, f) => sum + table[f], 0);
}

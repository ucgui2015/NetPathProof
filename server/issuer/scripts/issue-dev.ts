// Development helper: sign a configuration file with the PUBLIC test key and print the code and link.
//   node scripts/issue-dev.ts path/to/config.json [link base]
// Only clients built with the dev-keys feature accept the result.

import { readFileSync } from "node:fs";
import { importSigningKey, issue, toLink } from "../src/checkcode.ts";
import type { Config } from "../src/config.ts";
import { featurePoints, price } from "../src/pricing.ts";
import { TEST_SEED } from "./fixtures.ts";

const [file, base = "https://example.org/"] = process.argv.slice(2);
if (!file) {
  console.error("usage: node scripts/issue-dev.ts <config.json> [link base]");
  process.exit(2);
}
const config = JSON.parse(readFileSync(file, "utf8")) as Config;
const now = Math.floor(Date.now() / 1000);
config.iat ??= now;
config.exp ??= now + 7 * 24 * 3600;
const issued = await issue(config, await importSigningKey(TEST_SEED));
console.log(`code:      ${issued.codeDisplay}`);
console.log(`lookup id: ${issued.lookupId}`);
console.log(`features:  ${featurePoints(config).join(", ")} (${price(config)} points, placeholder prices)`);
console.log(`link:      ${toLink(issued, base)}`);

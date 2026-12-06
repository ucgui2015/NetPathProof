// Target policy. See spec/check-code-v1.md section 8.
// The client repeats these checks, and also checks every address a host name resolves to.

const FORBIDDEN_SUFFIXES = [".local", ".internal", ".lan", ".localhost"];

function parseIpv4(s: string): number[] | null {
  const m = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(s);
  if (!m) return null;
  // Leading zeros are rejected, as Rust's parser does. "010.1.2.3" then falls through to the numeric-host rule.
  if (m.slice(1).some((x) => x.length > 1 && x.startsWith("0"))) return null;
  const o = m.slice(1).map(Number);
  return o.every((x) => x <= 255) ? o : null;
}

export function isForbiddenIpv4(o: number[]): boolean {
  const [a, b] = o as [number, number, number, number];
  return (
    a === 0 || // "this network", unspecified
    a === 10 || // private
    a === 127 || // loopback
    (a === 100 && b >= 64 && b <= 127) || // carrier-grade NAT
    (a === 169 && b === 254) || // link-local
    (a === 172 && b >= 16 && b <= 31) || // private
    (a === 192 && b === 168) || // private
    a >= 224 // multicast, reserved, broadcast
  );
}

/** Expands an IPv6 literal to 8 groups. Returns null when it is not IPv6. */
function parseIpv6(input: string): number[] | null {
  let s = input;
  if (!s.includes(":")) return null;
  const zone = s.indexOf("%");
  if (zone >= 0) s = s.slice(0, zone);
  // Embedded IPv4 tail, e.g. ::ffff:10.0.0.1
  const lastColon = s.lastIndexOf(":");
  const tail = s.slice(lastColon + 1);
  if (tail.includes(".")) {
    const v4 = parseIpv4(tail);
    if (!v4) return null;
    const hi = ((v4[0]! << 8) | v4[1]!).toString(16);
    const lo = ((v4[2]! << 8) | v4[3]!).toString(16);
    s = `${s.slice(0, lastColon + 1)}${hi}:${lo}`;
  }
  const halves = s.split("::");
  if (halves.length > 2) return null;
  const parse = (part: string): number[] | null => {
    if (part === "") return [];
    const out: number[] = [];
    for (const g of part.split(":")) {
      if (!/^[0-9a-fA-F]{1,4}$/.test(g)) return null;
      out.push(parseInt(g, 16));
    }
    return out;
  };
  const head = parse(halves[0]!);
  const rest = halves.length === 2 ? parse(halves[1]!) : [];
  if (!head || !rest) return null;
  if (halves.length === 1) return head.length === 8 ? head : null;
  const fill = 8 - head.length - rest.length;
  if (fill < 1) return null;
  return [...head, ...new Array<number>(fill).fill(0), ...rest];
}

export function isForbiddenIpv6(g: number[]): boolean {
  const allZeroTo = (n: number) => g.slice(0, n).every((x) => x === 0);
  if (allZeroTo(8)) return true; // unspecified
  if (allZeroTo(7) && g[7] === 1) return true; // loopback
  const g0 = g[0]!;
  if ((g0 & 0xfe00) === 0xfc00) return true; // unique local fc00::/7
  if ((g0 & 0xffc0) === 0xfe80) return true; // link-local fe80::/10
  if ((g0 & 0xff00) === 0xff00) return true; // multicast
  // IPv4-mapped ::ffff:a.b.c.d and IPv4-compatible ::a.b.c.d
  if (allZeroTo(5) && (g[5] === 0xffff || g[5] === 0)) {
    return isForbiddenIpv4([g[6]! >> 8, g[6]! & 0xff, g[7]! >> 8, g[7]! & 0xff]);
  }
  // NAT64 well-known prefix 64:ff9b::/96
  if (g0 === 0x64 && g[1] === 0xff9b && g.slice(2, 6).every((x) => x === 0)) {
    return isForbiddenIpv4([g[6]! >> 8, g[6]! & 0xff, g[7]! >> 8, g[7]! & 0xff]);
  }
  return false;
}

/** Returns a reason when the host must not be used as a target, otherwise null. */
export function checkHost(host: unknown): string | null {
  if (typeof host !== "string" || host.length === 0 || host.length > 253) return "host is missing or too long";
  let h = host.toLowerCase();
  if (h.startsWith("[") && h.endsWith("]")) h = h.slice(1, -1);
  if (h.endsWith(".")) h = h.slice(0, -1);
  const v4 = parseIpv4(h);
  if (v4) return isForbiddenIpv4(v4) ? `address ${h} is not allowed` : null;
  if (h.includes(":")) {
    const v6 = parseIpv6(h);
    if (!v6) return `invalid address ${h}`;
    return isForbiddenIpv6(v6) ? `address ${h} is not allowed` : null;
  }
  // A dotted name made only of digits is something like "10.1" or "2130706433": reject, resolvers accept them as IPv4.
  if (/^[0-9.]+$/.test(h) || /^0x[0-9a-f]+$/.test(h)) return `ambiguous numeric host ${h}`;
  if (h === "localhost" || FORBIDDEN_SUFFIXES.some((s) => h.endsWith(s))) return `host ${h} is not allowed`;
  if (!h.includes(".")) return `host ${h} is not a public name`;
  if (!/^[a-z0-9_]([a-z0-9_-]*[a-z0-9_])?(\.[a-z0-9_]([a-z0-9_-]*[a-z0-9_])?)*$/.test(h)) {
    return `invalid host name ${h}`;
  }
  return null;
}

export function checkUrl(url: unknown): string | null {
  if (typeof url !== "string" || url.length > 2048) return "url is missing or too long";
  let u: URL;
  try {
    u = new URL(url);
  } catch {
    return "invalid url";
  }
  if (u.protocol !== "https:" && u.protocol !== "http:") return "only http and https are allowed";
  if (u.username !== "" || u.password !== "") return "credentials in url are not allowed";
  return checkHost(u.hostname);
}

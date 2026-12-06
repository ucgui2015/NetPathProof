// Crockford Base32 for check codes. See spec/check-code-v1.md section 1.

export const ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
export const CODE_BYTES = 10;
export const CODE_CHARS = 16;

/** 10 bytes -> 16 characters, most significant bits first. */
export function encodeCode(bytes: Uint8Array): string {
  if (bytes.length !== CODE_BYTES) throw new Error("check code must be 10 bytes");
  let acc = 0n;
  for (const b of bytes) acc = (acc << 8n) | BigInt(b);
  let s = "";
  for (let i = CODE_CHARS - 1; i >= 0; i--) {
    s += ALPHABET[Number((acc >> BigInt(i * 5)) & 31n)];
  }
  return s;
}

/** XXXX-XXXX-XXXX-XXXX */
export function formatCode(code: string): string {
  return code.match(/.{4}/g)!.join("-");
}

/** Strip separators, uppercase, map O->0 and I/L->1. Returns null when invalid. */
export function normalizeCode(input: string): string | null {
  const s = input
    .replace(/[\s-]/g, "")
    .toUpperCase()
    .replace(/O/g, "0")
    .replace(/[IL]/g, "1");
  if (s.length !== CODE_CHARS) return null;
  for (const ch of s) if (!ALPHABET.includes(ch)) return null;
  return s;
}

export function decodeCode(input: string): Uint8Array | null {
  const s = normalizeCode(input);
  if (s === null) return null;
  let acc = 0n;
  for (const ch of s) acc = (acc << 5n) | BigInt(ALPHABET.indexOf(ch));
  const out = new Uint8Array(CODE_BYTES);
  for (let i = CODE_BYTES - 1; i >= 0; i--) {
    out[i] = Number(acc & 0xffn);
    acc >>= 8n;
  }
  return out;
}

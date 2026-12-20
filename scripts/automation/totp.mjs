#!/usr/bin/env node
// Time-based one-time codes (RFC 6238: HMAC-SHA1, 30-second steps, 6 digits), the kind every
// authenticator app produces. Used by command.sh to check that an approval relayed through a
// chat assistant was made by a person holding the maintainer's authenticator.
//
//   totp.mjs verify <code> <unix-time>   secret in TOTP_SECRET (base32)
//       Prints the matching time step and exits 0, or exits 1. The code may come from any step
//       between BACK steps before the given time and FORWARD steps after it.
//   totp.mjs new-secret                  prints a new random base32 secret
//   totp.mjs uri <label>                 secret in TOTP_SECRET; prints the otpauth:// URI
//
// No dependencies: it runs on a bare runner.
import { createHmac, randomBytes, timingSafeEqual } from 'node:crypto';

const ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
const STEP_SECONDS = 30;
// A code typed into a chat and posted by an assistant arrives late; two minutes is allowed.
const BACK = 4;
const FORWARD = 1;

function base32Decode(text) {
  const clean = text.toUpperCase().replace(/[\s=-]/g, '');
  if (clean === '' || /[^A-Z2-7]/.test(clean)) throw new Error('secret is not base32');
  let bits = 0;
  let value = 0;
  const out = [];
  for (const ch of clean) {
    value = (value << 5) | ALPHABET.indexOf(ch);
    bits += 5;
    if (bits >= 8) {
      bits -= 8;
      out.push((value >>> bits) & 0xff);
    }
    value &= (1 << bits) - 1;
  }
  return Buffer.from(out);
}

function base32Encode(bytes) {
  let bits = 0;
  let value = 0;
  let out = '';
  for (const byte of bytes) {
    value = (value << 8) | byte;
    bits += 8;
    while (bits >= 5) {
      bits -= 5;
      out += ALPHABET[(value >>> bits) & 31];
    }
    value &= (1 << bits) - 1;
  }
  if (bits > 0) out += ALPHABET[(value << (5 - bits)) & 31];
  return out;
}

function codeAt(key, step) {
  const counter = Buffer.alloc(8);
  counter.writeBigUInt64BE(BigInt(step));
  const mac = createHmac('sha1', key).update(counter).digest();
  const offset = mac[mac.length - 1] & 0x0f;
  const number = (mac.readUInt32BE(offset) & 0x7fffffff) % 1_000_000;
  return String(number).padStart(6, '0');
}

function secretFromEnv() {
  const secret = process.env.TOTP_SECRET ?? '';
  const key = base32Decode(secret);
  if (key.length < 10) throw new Error('secret is too short');
  return { secret: secret.toUpperCase().replace(/[\s=-]/g, ''), key };
}

function main() {
  const [command, ...args] = process.argv.slice(2);
  switch (command) {
    case 'verify': {
      const [code, time] = args;
      if (!/^[0-9]{6}$/.test(code ?? '') || !/^[0-9]+$/.test(time ?? '')) return 2;
      const { key } = secretFromEnv();
      const now = Math.floor(Number(time) / STEP_SECONDS);
      for (let step = now + FORWARD; step >= Math.max(0, now - BACK); step--) {
        if (timingSafeEqual(Buffer.from(codeAt(key, step)), Buffer.from(code))) {
          console.log(step);
          return 0;
        }
      }
      return 1;
    }
    case 'new-secret':
      console.log(base32Encode(randomBytes(20)));
      return 0;
    case 'uri': {
      const { secret } = secretFromEnv();
      const issuer = 'NetPathProof';
      const label = encodeURIComponent(`${issuer}:${args[0] ?? 'approval'}`);
      console.log(`otpauth://totp/${label}?secret=${secret}&issuer=${issuer}&algorithm=SHA1&digits=6&period=30`);
      return 0;
    }
    default:
      console.error('usage: totp.mjs verify <code> <unix-time> | new-secret | uri <label>');
      return 2;
  }
}

try {
  process.exit(main());
} catch (error) {
  console.error(`totp: ${error.message}`);
  process.exit(2);
}

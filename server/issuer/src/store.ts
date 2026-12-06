// Storage interface for issued codes. The platform stores ciphertext only, keyed by lookup id.
// It never stores the code, the key or the plaintext configuration.

export interface StoredCode {
  blob: Uint8Array;
  /** Unix seconds. Copied from the configuration so expiry needs no decryption. */
  exp: number;
  /** Set on first redemption. */
  deviceId: string | null;
  revoked: boolean;
}

export interface CodeStore {
  put(lookupId: string, value: StoredCode): Promise<void>;
  get(lookupId: string): Promise<StoredCode | null>;
  /** Atomically binds the code to a device if it is unbound. Returns the stored value afterwards. */
  bind(lookupId: string, deviceId: string): Promise<StoredCode | null>;
}

/** In-memory store for tests and local development. Production uses a durable store. */
export class MemoryStore implements CodeStore {
  private readonly map = new Map<string, StoredCode>();

  async put(lookupId: string, value: StoredCode): Promise<void> {
    this.map.set(lookupId, value);
  }

  async get(lookupId: string): Promise<StoredCode | null> {
    return this.map.get(lookupId) ?? null;
  }

  async bind(lookupId: string, deviceId: string): Promise<StoredCode | null> {
    const v = this.map.get(lookupId);
    if (!v) return null;
    if (v.deviceId === null) v.deviceId = deviceId;
    return v;
  }
}

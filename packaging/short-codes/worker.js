// ShulkDS Short Invite Code Worker
// Strongly-consistent short/custom code -> long invite code lookup using a SQLite Durable Object.
// Supports unique active codes, optional single-use codes, host release tokens, and 12-hour expiry.

const ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const DEFAULT_TTL_SECS = 12 * 60 * 60;
const MAX_TTL_SECS = 24 * 60 * 60;
const MAX_INVITE_LEN = 1024;
const MIN_CODE_LEN = 4;
const MAX_CODE_LEN = 16;

function json(data, status = 200) {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      "content-type": "application/json; charset=utf-8",
      "access-control-allow-origin": "*",
      "access-control-allow-methods": "GET, POST, DELETE, OPTIONS",
      "access-control-allow-headers": "content-type, authorization",
    },
  });
}

function normalizeCode(raw) {
  if (typeof raw !== "string") return null;
  const code = raw.trim().toUpperCase().replace(/[\s-]+/g, "");
  if (code.length < MIN_CODE_LEN || code.length > MAX_CODE_LEN) return null;
  if (!/^[A-Z0-9]+$/.test(code)) return null;
  return code;
}

function randomCode() {
  const bytes = new Uint8Array(6);
  crypto.getRandomValues(bytes);
  let out = "";
  for (let i = 0; i < 6; i++) {
    out += ALPHABET[bytes[i] % ALPHABET.length];
  }
  return out;
}

function randomToken() {
  const bytes = new Uint8Array(18);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

export class ShortCodeStore {
  constructor(state) {
    this.state = state;
    this.sql = state.storage.sql;
    this.sql.exec(`
      CREATE TABLE IF NOT EXISTS codes (
        code TEXT PRIMARY KEY,
        invite TEXT NOT NULL,
        single_use INTEGER NOT NULL DEFAULT 0,
        delete_token TEXT NOT NULL,
        expires_at INTEGER NOT NULL
      )
    `);
  }

  purgeExpired(now) {
    this.sql.exec("DELETE FROM codes WHERE expires_at <= ?", now);
  }

  async fetch(request) {
    const url = new URL(request.url);
    const now = Math.floor(Date.now() / 1000);
    this.purgeExpired(now);

    if (request.method === "POST" && url.pathname === "/api/codes") {
      let body;
      try {
        body = await request.json();
      } catch {
        return json({ error: "Invalid JSON body" }, 400);
      }

      const invite = typeof body.invite === "string" ? body.invite.trim() : "";
      if (!invite || invite.length > MAX_INVITE_LEN) {
        return json({ error: "Invalid invite code" }, 400);
      }

      const singleUse = Boolean(body.single_use);
      const ttl = Math.max(
        60,
        Math.min(MAX_TTL_SECS, Number(body.ttl_secs) || DEFAULT_TTL_SECS),
      );
      const expiresAt = now + ttl;
      const deleteToken = randomToken();

      let code = null;
      if (body.code !== undefined && body.code !== null && body.code !== "") {
        code = normalizeCode(body.code);
        if (!code) {
          return json(
            { error: "Custom code must be 4-16 letters, numbers, or dashes" },
            400,
          );
        }
        const existing = this.sql
          .exec("SELECT code FROM codes WHERE code = ?", code)
          .toArray();
        if (existing.length > 0) {
          return json({ error: "That code is already in use" }, 409);
        }
      } else {
        for (let attempt = 0; attempt < 20; attempt++) {
          const candidate = randomCode();
          const existing = this.sql
            .exec("SELECT code FROM codes WHERE code = ?", candidate)
            .toArray();
          if (existing.length === 0) {
            code = candidate;
            break;
          }
        }
        if (!code) {
          return json({ error: "Could not allocate a unique code" }, 503);
        }
      }

      this.sql.exec(
        "INSERT INTO codes (code, invite, single_use, delete_token, expires_at) VALUES (?, ?, ?, ?, ?)",
        code,
        invite,
        singleUse ? 1 : 0,
        deleteToken,
        expiresAt,
      );

      return json(
        {
          code,
          delete_token: deleteToken,
          single_use: singleUse,
          expires_at: expiresAt,
        },
        201,
      );
    }

    const match = url.pathname.match(/^\/api\/codes\/([^/]+)$/);
    if (!match) {
      return json({ error: "Not found" }, 404);
    }

    const code = normalizeCode(decodeURIComponent(match[1]));
    if (!code) {
      return json({ error: "Invalid code format" }, 400);
    }

    if (request.method === "GET") {
      const rows = this.sql
        .exec(
          "SELECT invite, single_use FROM codes WHERE code = ? AND expires_at > ?",
          code,
          now,
        )
        .toArray();
      if (rows.length === 0) {
        return json({ error: "Code not found, expired, or already used" }, 404);
      }
      const row = rows[0];
      if (row.single_use === 1) {
        this.sql.exec("DELETE FROM codes WHERE code = ?", code);
      }
      return json({
        code,
        invite: row.invite,
        single_use: row.single_use === 1,
      });
    }

    if (request.method === "DELETE") {
      const auth = request.headers.get("authorization") || "";
      const token = auth.startsWith("Bearer ")
        ? auth.slice(7).trim()
        : url.searchParams.get("token") || "";
      if (!token) {
        return json({ error: "Missing delete token" }, 401);
      }
      const rows = this.sql
        .exec("SELECT delete_token FROM codes WHERE code = ?", code)
        .toArray();
      if (rows.length === 0) {
        return json({ ok: true });
      }
      if (rows[0].delete_token !== token) {
        return json({ error: "Invalid delete token" }, 403);
      }
      this.sql.exec("DELETE FROM codes WHERE code = ?", code);
      return json({ ok: true });
    }

    return json({ error: "Method not allowed" }, 405);
  }
}

export default {
  async fetch(request, env) {
    if (request.method === "OPTIONS") {
      return json({}, 204);
    }
    const id = env.STORE.idFromName("global");
    const stub = env.STORE.get(id);
    return stub.fetch(request);
  },
};

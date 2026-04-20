/**
 * Bearer-token auth middleware.
 *
 * Every request must send `Authorization: Bearer <VRA_AGENT_API_SECRET>`.
 * Missing or mismatched tokens receive a 401. The shared secret is validated
 * once at boot in `config.ts`, so if we get this far the server has a secret
 * to compare against.
 *
 * This is a coarse, single-tenant gate for v0. It is NOT a substitute for
 * per-user auth — it exists to stop opportunistic abuse of a publicly
 * deployed endpoint (URL leaks, scanners, curious passersby). Once users have
 * accounts, replace with per-device tokens.
 *
 * Uses a constant-time string compare to avoid leaking information about
 * the secret through response-time side channels.
 */

import { createMiddleware } from 'hono/factory';
import { timingSafeEqual } from 'node:crypto';

import { config } from '../config.js';

const BEARER_PREFIX_RE = /^Bearer\s+/i;

function safeEqual(a: string, b: string): boolean {
  const ab = Buffer.from(a, 'utf8');
  const bb = Buffer.from(b, 'utf8');
  // timingSafeEqual requires equal-length inputs; short-circuit on mismatch
  // but still run the compare so the timing profile is stable for equal-length
  // wrong tokens (the realistic attack shape).
  if (ab.length !== bb.length) return false;
  return timingSafeEqual(ab, bb);
}

export const bearerAuth = createMiddleware(async (c, next) => {
  const header = c.req.header('authorization') ?? '';
  const token = header.replace(BEARER_PREFIX_RE, '').trim();

  if (!token || !safeEqual(token, config.apiSecret)) {
    return c.json({ error: 'unauthorized' }, 401);
  }

  await next();
});

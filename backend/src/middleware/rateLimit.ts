/**
 * Per-IP rate limit: 30 requests per 24 hours.
 *
 * Uses hono-rate-limiter's default in-memory store. This means the count
 * resets on every Railway redeploy/restart — acceptable for v0 because:
 *   - legitimate users benefit from a reset if we deploy a fix
 *   - attackers cannot trigger redeploys on demand
 *   - the real financial backstop is the OpenAI account spending cap, not this
 *
 * Key is pulled from `x-forwarded-for` which Railway populates. The middleware
 * falls back to a sentinel when absent so local curl without the header still
 * gets rate-limited rather than bypassing unexpectedly.
 *
 * Note on bypasses: a motivated attacker can rotate IPs (residential proxies,
 * cloud VMs, IPv6) and defeat this. That is a known v0 limitation and is why
 * the OpenAI-side spending cap is the authoritative defense. This middleware
 * filters casual abuse cheaply.
 */

import { rateLimiter } from 'hono-rate-limiter';
import type { Context } from 'hono';

const ONE_DAY_MS = 24 * 60 * 60 * 1000;
const LIMIT_PER_DAY = 30;

function clientKey(c: Context): string {
  const forwarded = c.req.header('x-forwarded-for');
  if (forwarded) {
    // x-forwarded-for can be a comma-separated chain; the first entry is the
    // original client per RFC 7239. Trim to guard against spurious spaces.
    return forwarded.split(',')[0]!.trim();
  }
  return 'unknown';
}

export const dailyRateLimit = rateLimiter({
  windowMs: ONE_DAY_MS,
  limit: LIMIT_PER_DAY,
  standardHeaders: 'draft-7',
  keyGenerator: clientKey,
  handler: (c) =>
    c.json(
      {
        error: 'rate_limited',
        message: `Exceeded ${LIMIT_PER_DAY} requests in the last 24 hours.`,
      },
      429,
    ),
});

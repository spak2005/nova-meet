/**
 * Structured request logging.
 *
 * Emits one JSON line per completed request to stdout. Railway ingests stdout
 * automatically so no extra plumbing is required; if we ever move off Railway
 * the same lines work with any standard log shipper.
 *
 * Shape (stable — grep/query against this):
 *   { ts, method, path, ip, status, ms }
 *
 * Mounted globally so health checks, 401s, and 429s are all observable.
 * Observability is the only way to notice abuse in time to rotate the secret.
 */

import { createMiddleware } from 'hono/factory';
import type { Context } from 'hono';

function clientIp(c: Context): string {
  const forwarded = c.req.header('x-forwarded-for');
  if (forwarded) return forwarded.split(',')[0]!.trim();
  return 'unknown';
}

export const requestLogger = createMiddleware(async (c, next) => {
  const start = Date.now();
  await next();
  const entry = {
    ts: new Date().toISOString(),
    method: c.req.method,
    path: c.req.path,
    ip: clientIp(c),
    status: c.res.status,
    ms: Date.now() - start,
  };
  // JSON.stringify never throws on this plain object; log in one write so
  // lines don't get interleaved with concurrent requests.
  console.log(JSON.stringify(entry));
});

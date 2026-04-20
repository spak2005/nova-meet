import { serve } from '@hono/node-server';
import { Hono } from 'hono';

import { config } from './config.js';
import { bearerAuth } from './middleware/auth.js';
import { requestLogger } from './middleware/logging.js';
import { dailyRateLimit } from './middleware/rateLimit.js';
import { checkpointsRouter } from './routes/checkpoints.js';
import { draftFollowupRouter } from './routes/draftFollowup.js';

const app = new Hono();

// Global: log every request (health checks, 401s, 429s all observable).
app.use('*', requestLogger);

// /v1/* is gated: auth first so bad tokens never eat rate-limit budget,
// then per-IP rate limit so a valid token can't drain the proxy unbounded.
app.use('/v1/*', bearerAuth);
app.use('/v1/*', dailyRateLimit);

app.get('/health', (c) => c.json({ ok: true }));
app.route('/v1/draft-followup', draftFollowupRouter);
app.route('/v1/checkpoints', checkpointsRouter);

serve({ fetch: app.fetch, port: config.port }, (info) => {
  console.log(`vra-agent-backend listening on http://localhost:${info.port}`);
});

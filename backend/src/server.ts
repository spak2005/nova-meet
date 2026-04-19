import { serve } from '@hono/node-server';
import { Hono } from 'hono';

import { config } from './config.js';
import { draftFollowupRouter } from './routes/draftFollowup.js';

const app = new Hono();

app.get('/health', (c) => c.json({ ok: true }));
app.route('/v1/draft-followup', draftFollowupRouter);

serve({ fetch: app.fetch, port: config.port }, (info) => {
  console.log(`vra-agent-backend listening on http://localhost:${info.port}`);
});

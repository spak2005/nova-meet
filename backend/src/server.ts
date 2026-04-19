import { serve } from '@hono/node-server';
import { Hono } from 'hono';

import { config } from './config.js';

const app = new Hono();

app.get('/health', (c) => c.json({ ok: true }));

serve({ fetch: app.fetch, port: config.port }, (info) => {
  console.log(`vra-agent-backend listening on http://localhost:${info.port}`);
});

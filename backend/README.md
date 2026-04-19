# vra-agent backend

Stateless OpenAI proxy that drafts post-meeting follow-up emails for the
vra-agent desktop app. Lives in the same monorepo as the desktop app
(`frontend/`), but is deployed independently to Railway.

The desktop app calls a single endpoint here and streams back a structured
follow-up draft (subject, recipients, body, action items). No persistence,
no auth, no rate limiting in v0 — those land later.

## Layout

```
meetily/                     <- repo root
├── frontend/                <- desktop app (Tauri + Next.js)
└── backend/                 <- you are here (Node + Hono OpenAI proxy)
    ├── Dockerfile
    ├── railway.json
    └── src/
        ├── server.ts        <- Hono app + serve()
        ├── config.ts        <- env validation
        ├── llm/
        │   ├── openai.ts    <- model constant + draft/stream functions
        │   ├── prompt.ts    <- system prompt + PROMPT_VERSION
        │   └── schema.ts    <- FollowupDraft type + JSON Schema
        └── routes/
            └── draftFollowup.ts  <- POST /v1/draft-followup (SSE)
```

## Local development

```bash
cd backend
npm install
cp .env.example .env        # then fill in OPENAI_API_KEY
npm run dev                 # tsx watch on http://localhost:8787
```

Smoke test:

```bash
curl http://localhost:8787/health
# {"ok":true}
```

End-to-end SSE test:

```bash
curl -N -X POST http://localhost:8787/v1/draft-followup \
  -H 'content-type: application/json' \
  -d '{
    "meetingId": "test-1",
    "title": "Weekly sync",
    "transcript": "Alice: lets ship the redesign by friday. Bob: ill handle copy. Alice: ill cover QA."
  }'
```

You should see a stream of `event: token` lines followed by a single
`event: done` line containing the parsed `{ subject, recipients, body_markdown, action_items }`.

## API

### `GET /health`

Returns `{ "ok": true }`. Used by Railway as the healthcheck.

### `POST /v1/draft-followup`

Request body:

```json
{
  "meetingId": "string (required, opaque to the server)",
  "title":     "string (required, used in the prompt)",
  "transcript":"string (required, <= 500k chars)"
}
```

Response: `text/event-stream`

| Event   | Data                                                   | Meaning                                |
| ------- | ------------------------------------------------------ | -------------------------------------- |
| `token` | `{ "delta": "..." }`                                   | Incremental JSON tokens from the model |
| `done`  | `{ "meetingId", "promptVersion", "draft": {...} }`     | Final parsed FollowupDraft             |
| `error` | `{ "message": "..." }`                                 | LLM call failed mid-stream             |

`draft` shape:

```ts
{
  subject: string;
  recipients: { name: string; email: string | null }[];
  body_markdown: string;
  action_items: { owner: string | null; task: string; due: string | null }[];
}
```

Validation errors return a synchronous `400` JSON before the stream opens.

## Deployment (Railway)

This is a monorepo, so Railway needs to be told which directory belongs to
this service and to only redeploy when files inside it change. Configure
once in the Railway dashboard for the `vra-agent-backend` service:

| Setting              | Value          |
| -------------------- | -------------- |
| Root Directory       | `backend`      |
| Watch Paths          | `backend/**`   |

The build/deploy contract itself is checked in via `railway.json` and
`Dockerfile`, so subsequent changes don't require dashboard edits.

Required environment variables:

| Variable          | Notes                                    |
| ----------------- | ---------------------------------------- |
| `OPENAI_API_KEY`  | Server-side OpenAI key. Required.        |
| `PORT`            | Provided by Railway automatically.       |

## What this service is NOT (v0)

- Not authenticated. Anyone who knows the URL can call it.
- Not rate-limited.
- Stateless. No database, no user accounts, no usage tracking.
- Hardcoded to one model: `gpt-5.4-mini`.

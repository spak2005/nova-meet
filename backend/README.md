# vra-agent backend

Stateless OpenAI proxy that drafts post-meeting follow-up emails for the
vra-agent desktop app. Lives in the same monorepo as the desktop app
(`frontend/`), but is deployed independently to Railway.

The desktop app calls a single endpoint here and gets back a structured
follow-up draft (subject, recipients, body, action items) once the model
finishes. No persistence, no auth, no rate limiting in v0 — those land later.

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
    │   ├── openai.ts    <- model constant + draftFollowup()
    │   ├── prompt.ts    <- system prompt + PROMPT_VERSION
    │   └── schema.ts    <- FollowupDraft type + JSON Schema
    └── routes/
        └── draftFollowup.ts  <- POST /v1/draft-followup (JSON)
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

End-to-end test:

```bash
curl -X POST http://localhost:8787/v1/draft-followup \
  -H 'content-type: application/json' \
  -d '{
    "meetingId": "test-1",
    "title": "Weekly sync",
    "transcript": "Alice: lets ship the redesign by friday. Bob: ill handle copy. Alice: ill cover QA."
  }'
```

You should see a single JSON response containing
`{ meetingId, promptVersion, draft: { subject, recipients, body_markdown, action_items } }`.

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

Response: `application/json`

| Status | Body                                                                         |
| ------ | ---------------------------------------------------------------------------- |
| `200`  | `{ "meetingId", "promptVersion", "draft": {...} }`                           |
| `400`  | `{ "error": "invalid_request", "issues": [{ "path", "message" }] }`          |
| `502`  | `{ "error": "llm_failed", "message": "..." }` (OpenAI call failed)           |

`draft` shape:

```ts
{
  subject: string;
  recipients: { name: string; email: string | null }[];
  body_markdown: string;
  action_items: { owner: string | null; task: string; due: string | null }[];
}
```

### `POST /v1/checkpoints`

Narrow extractor that pulls explicit next-steps out of a transcript. Cheaper
and faster than `/v1/draft-followup` — the desktop app fires this
automatically when a meeting ends to populate the post-meeting Checkpoints
card.

Request body:

```json
{
  "meetingId": "string (required, opaque to the server)",
  "title":     "string (required, used in the prompt)",
  "transcript":"string (required, <= 500k chars)"
}
```

Response: `application/json`

| Status | Body                                                                         |
| ------ | ---------------------------------------------------------------------------- |
| `200`  | `{ "meetingId", "promptVersion", "items": [...] }`                           |
| `400`  | `{ "error": "invalid_request", "issues": [{ "path", "message" }] }`          |
| `502`  | `{ "error": "llm_failed", "message": "..." }` (OpenAI call failed)           |

`items` shape:

```ts
{
  owner: string | null;     // committed participant, null if unclear
  task: string;             // imperative verb phrase
  due: string | null;       // free-form timeframe, null if none stated
}[]
```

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

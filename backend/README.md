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

End-to-end test (token must match `VRA_AGENT_API_SECRET` in your `.env`):

```bash
curl -X POST http://localhost:8787/v1/draft-followup \
  -H "authorization: Bearer $VRA_AGENT_API_SECRET" \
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

### Auth

Every `/v1/*` endpoint requires a shared bearer token:

```
Authorization: Bearer <VRA_AGENT_API_SECRET>
```

The token is validated with a constant-time compare against
`VRA_AGENT_API_SECRET` (env var, required at boot). Missing or mismatched
tokens return `401 {"error":"unauthorized"}`. `/health` is not gated.

This is a single shared secret, not per-user auth. It exists to stop
opportunistic abuse of a publicly deployed endpoint; the authoritative
financial backstop is the spending cap set on the OpenAI account.

### Rate limiting

Every `/v1/*` endpoint is rate-limited to **30 requests per 24 hours per IP**
(keyed on `x-forwarded-for`, which Railway populates). Exceeding the limit
returns `429 {"error":"rate_limited", ...}`. Counts are held in-memory and
reset on every redeploy/restart.

A determined attacker can bypass per-IP limits by rotating IPs; that is a
known v0 limitation and is why the OpenAI spending cap is the real cap.

### Logging

Every request emits one JSON line to stdout:

```json
{"ts":"2026-04-20T15:00:00.000Z","method":"POST","path":"/v1/draft-followup","ip":"1.2.3.4","status":200,"ms":1234}
```

Railway ingests stdout, so logs are visible in the dashboard with no extra
setup.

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
| `200`  | `{ "meetingId", "promptVersion", "draft": {...} }` (draft produced)          |
| `200`  | `{ "meetingId", "promptVersion", "empty": true }` (transcript non-meaningful — see below) |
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
| `200`  | `{ "meetingId", "promptVersion", "items": [...] }` (items extracted)         |
| `200`  | `{ "meetingId", "promptVersion", "empty": true }` (transcript non-meaningful — see below) |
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

| Variable               | Notes                                                                                                 |
| ---------------------- | ----------------------------------------------------------------------------------------------------- |
| `OPENAI_API_KEY`       | Server-side OpenAI key. Required.                                                                     |
| `VRA_AGENT_API_SECRET` | Shared bearer token the desktop app must send on every `/v1/*` request. Required. Rotate by redeploy. |
| `PORT`                 | Provided by Railway automatically.                                                                    |

Generate the secret with `openssl rand -hex 32`. The same value must be baked
into the desktop app at build time via `frontend/src-tauri/.env`. Rotating it
is a coordinated action: change the Railway env var, ship a new desktop build,
old builds will get 401s.

### Empty-transcript short-circuit

Both `/v1/draft-followup` and `/v1/checkpoints` run a pre-flight quality
heuristic (`src/transcriptQuality.ts`) on the supplied transcript before
calling OpenAI. If the transcript is obviously non-meaningful — silence,
whitespace-only, known Whisper hallucinations (`[BLANK_AUDIO]`, `[MUSIC]`,
bare `"you"`, `"Thanks for watching!"`, etc.), under 15 clean characters,
or fewer than 4 distinct words — the request returns `200` with
`{ empty: true }` **without** contacting OpenAI.

This is defense-in-depth: the desktop app runs the same check in Rust
before reaching the proxy, so in practice this branch only fires on
third-party callers with the shared bearer token. It exists to protect
the OpenAI spending cap from being drained on silent-meeting input
regardless of which client is calling.

Rejection thresholds and the hallucination list in `transcriptQuality.ts`
**must** mirror the Rust module at
`frontend/src-tauri/src/transcript_quality.rs`. Unit tests for the
heuristic live on the Rust side (`cargo test transcript_quality`) and
are the source of truth for behaviour parity.

## What this service is NOT (v0)

- Auth is a single shared bearer token, not per-user. A leaked secret grants
  full access; rotating means coordinating a new desktop release.
- Rate limiting is per-IP only (30/day). IP rotation defeats it.
- Stateless. No database, no user accounts, no usage tracking.
- Hardcoded to one model: `gpt-5.4-mini`.


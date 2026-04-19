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
    └── src/
```

## Local development

Will be wired up in subsequent commits (B1–B6 add `package.json`, TypeScript,
Hono, the `/health` endpoint, and so on). Once those land:

```bash
cd backend
npm install
cp .env.example .env        # add your OPENAI_API_KEY
npm run dev                 # starts on http://localhost:8787
curl http://localhost:8787/health
```

## Deployment (Railway)

This is a monorepo, so Railway needs to be told which directory belongs to
this service and to only redeploy when files inside it change. Configure
these once in the Railway dashboard for the `vra-agent-backend` service:

| Setting              | Value          |
| -------------------- | -------------- |
| Root Directory       | `backend`      |
| Watch Paths          | `backend/**`   |
| Healthcheck Path     | `/health`      |
| Start Command        | `npm start`    |

Required environment variables:

| Variable          | Notes                                    |
| ----------------- | ---------------------------------------- |
| `OPENAI_API_KEY`  | Server-side OpenAI key. Required.        |
| `PORT`            | Provided by Railway automatically.       |

A `railway.json` and `Dockerfile` will land in this directory in commits
B17 and B18 to make the service config reproducible from code rather than
only from the dashboard.

## What this service is NOT (v0)

- Not authenticated. Anyone who knows the URL can call it.
- Not rate-limited.
- Stateless. No database, no user accounts, no usage tracking.
- Hardcoded to one model: `gpt-5.4-mini`.

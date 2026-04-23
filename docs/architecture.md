# System architecture

Nova is a self-contained desktop app built with [Tauri 2](https://tauri.app/). A Rust core does the heavy lifting (audio, transcription, storage, IPC), a Next.js 14 + React 18 UI renders everything, and a small optional Hono service sits outside the binary to proxy OpenAI calls for two specific post-meeting features.

## High-level diagram

```mermaid
flowchart LR
  subgraph desktop [Nova desktop app]
    UI["Next.js UI (React 18 + Tailwind)"]
    Core["Rust core (Tauri 2)"]
    Audio["Audio pipeline (cpal, VAD, mixer)"]
    Whisper["Whisper.cpp (local, GPU-accelerated)"]
    DB[("SQLite (sqlx)")]
  end
  subgraph cloud [Optional cloud]
    Proxy["vra-agent-backend (Hono)"]
    OpenAI["OpenAI API"]
  end
  UI <-->|"Tauri invoke + events"| Core
  Core --> Audio
  Audio --> Whisper
  Core --> DB
  Core -.->|"opt-in: /v1/checkpoints, /v1/draft-followup"| Proxy
  Proxy --> OpenAI
```

## Components

### Frontend — Next.js UI

Located in [frontend/src/](../frontend/src/). The UI is a React 18 + Tailwind app rendered by Tauri's embedded webview. State is split across React contexts:

- `RecordingStateContext` — recording lifecycle (idle, recording, stopping, processing, saving)
- `TranscriptContext` — live transcript stream and meeting title
- `ConfigContext` — user configuration and selected audio devices
- `Sidebar/SidebarProvider` — meeting list, current meeting, global sidebar state

Rich component surface: device selection, audio level meter, virtualized transcript view, checkpoints and follow-up panels, onboarding flow, transcript recovery, Homebrew / legacy database import, and a settings panel.

### Rust core — Tauri commands + subsystems

Located in [frontend/src-tauri/src/](../frontend/src-tauri/src/). Entry point is `lib.rs`. Subsystems:

- **`audio/`** — capture, mixing, recording, and VAD filtering. Microphone and system audio arrive asynchronously and are aligned in a ring buffer. A professional mixer applies RMS-based ducking to keep the mic audible when system audio is loud. A dual-path pipeline routes the mixed stream to a recording file and, in parallel, sends only VAD-positive chunks to Whisper.
- **`whisper_engine/`** — wraps [whisper.cpp](https://github.com/ggerganov/whisper.cpp) via `whisper-rs`. GPU backends are selected at build time via Cargo features (`metal`, `coreml`, `cuda`, `vulkan`, `hipblas`, `openblas`); CPU fallback is always available.
- **`database/`** — SQLite via `sqlx` with a repository pattern (`meeting.rs`, `transcript.rs`, `checkpoints.rs`, `followup.rs`, `setting.rs`). Migrations live in `frontend/src-tauri/migrations/`.
- **`checkpoints/`** — post-meeting checkpoint extraction. Fires automatically when a meeting ends and the transcript passes a local quality heuristic. Calls the proxy.
- **`followup/`** — drafted follow-up emails (subject, recipients, body, action items). User-triggered. Calls the proxy.
- **`api/`** — Tauri commands exposed to the UI (meetings, transcripts, search, settings).
- **`notifications/` and `tray.rs`** — native OS notifications and system tray integration.
- **`onboarding.rs`** — onboarding state / model download flow.
- **`transcript_quality.rs`** — shared heuristic that filters silent / hallucinated / too-short transcripts before they are sent to Whisper or the proxy.

### Audio pipeline

Two parallel paths off a single capture stream:

```mermaid
flowchart TD
  mic[Microphone]
  sys[System audio]
  ring["Ring buffer (50ms windows)"]
  mixer["Professional mixer (RMS ducking)"]
  save[Recording file]
  vad[VAD]
  whisper[Whisper engine]
  db[(SQLite)]
  events[Tauri events to UI]
  mic --> ring
  sys --> ring
  ring --> mixer
  mixer --> save
  ring --> vad
  vad --> whisper
  whisper --> db
  whisper --> events
```

### Storage

SQLite database per install:

- macOS: `~/Library/Application Support/Nova/`
- Windows: `%APPDATA%\Nova\`
- Linux: `~/.config/Nova/`

Whisper models live in a `models/` subfolder of the same directory. Recordings are written to `~/Movies/nova-recordings` on macOS, `~/Music/nova-recordings` on Windows, and `~/Documents/nova-recordings` on Linux (overridable in preferences).

### Optional cloud — vra-agent-backend

Located in [backend/](../backend/). Stateless Hono service deployed on Railway. Only two endpoints:

| Endpoint | Purpose |
| -------- | ------- |
| `POST /v1/checkpoints` | Extracts explicit next-steps from a transcript for the Checkpoints card. |
| `POST /v1/draft-followup` | Drafts a follow-up email (subject, recipients, body, action items). |

Both take `{ meetingId, title, transcript }` and are gated by a shared bearer token baked into the desktop binary at build time. The desktop client runs the same transcript-quality heuristic locally as the server, so silent meetings are short-circuited without ever hitting the network. See [backend/README.md](../backend/README.md) for the full contract, rate limits, and Railway deployment notes.

The desktop app can be built without this service by simply not setting `VRA_AGENT_BACKEND_URL` / `VRA_AGENT_API_SECRET` — the rest of the app continues to work and the affected features fail loudly at call time.

## Communication patterns

- **Frontend → Rust**: Tauri `invoke('command_name', { args })`. Commands are registered in `lib.rs`.
- **Rust → Frontend**: Tauri `app.emit('event-name', payload)`. The UI subscribes via `listen(...)`.
- **Shared state in Rust**: `Arc<RwLock<T>>` for async-accessed state, `Arc<AtomicBool>` for flags. Audio capture channels use `tokio::sync::mpsc`.

## Build-time feature selection

The Whisper backend is decided at build time, not runtime, via Cargo features. The wrapper script [frontend/build-gpu.sh](../frontend/build-gpu.sh) runs `scripts/auto-detect-gpu.js` to pick the best feature for the host and then calls `pnpm run tauri:build`. There is no separate sidecar binary — Whisper is linked into the Tauri binary directly through `whisper-rs`. Details in [docs/GPU_ACCELERATION.md](GPU_ACCELERATION.md).

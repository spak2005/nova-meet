<div align="center">

# Nova

**A local-first meeting recorder that turns a conversation into owners, deadlines and a follow-up email.**<br/>
Records microphone and system audio, transcribes on device with Whisper.cpp, and, when the meeting ends, extracts action items and drafts the follow-up through a small hardened proxy.

![Tauri](https://img.shields.io/badge/Tauri-2-24c8db?logo=tauri&logoColor=white) ![Rust](https://img.shields.io/badge/Rust-1.77+-b7410e?logo=rust&logoColor=white) ![Next.js](https://img.shields.io/badge/Next.js-14-111?logo=nextdotjs&logoColor=white) ![Whisper](https://img.shields.io/badge/Whisper.cpp-on_device-7a5cff) ![Hono](https://img.shields.io/badge/proxy-Hono-e36002?logo=hono&logoColor=white) ![License](https://img.shields.io/badge/license-MIT-yellow)

<img src="docs/media/demo.svg" width="100%" alt="Animated illustration: a meeting is recorded and transcribed on device, the transcript passes a quality check, a checkpoint card with owners and due dates slides in, and a follow-up email is drafted"/>

</div>

> [!NOTE]
> **Nova is built on [Meetily](https://github.com/Zackriya-Solutions/meetily) by [Zackriya Solutions](https://github.com/Zackriya-Solutions)**, an open-source, privacy-first meeting assistant (MIT). The desktop shell, audio pipeline, Whisper integration and storage layer are theirs, and the full upstream history is preserved in this repository. Nova narrows Meetily to one job, getting from a meeting to the next actions, and adds the post-meeting pipeline described below. See [Credits](#credits) for exactly what came from where.

## Why

A meeting's value is in what happens after it: who does what, by when, and the email that tells everyone. Transcripts alone don't do that, and sending every word of a private conversation to a cloud service is a poor default.

Nova keeps the conversation on your machine. Audio capture, voice activity detection, mixing and transcription all run locally. Only when a meeting ends, and only the finished transcript, goes to a stateless proxy that returns structured action items and a draft follow-up. Recordings never leave the device.

## Architecture

<img src="docs/media/architecture.svg" width="100%" alt="Device: capture, VAD and mix, Whisper.cpp, live UI and SQLite; after the meeting: meeting-saved trigger, transcript quality gate and job runner; optional proxy: bearer auth, rate limit and OpenAI structured output"/>

| Layer | What it does | Where |
|---|---|---|
| Capture | Mic and system audio in parallel (cpal, Core Audio tap on macOS) | `frontend/src-tauri/src/audio/` |
| Pre-processing | Voice activity detection drops silence before Whisper (~70% less work); RMS-based ducking and clipping guard when mixing | `audio/` |
| Transcription | Whisper.cpp in-process with Metal, CoreML, CUDA, Vulkan, HIPBlas, OpenBLAS or CPU | `whisper_engine/` |
| Storage | SQLite via sqlx, with migrations; crash recovery for in-flight transcripts | `database/`, `migrations/` |
| Post-meeting | Quality gate, async job runner, checkpoints and follow-ups | `checkpoints/`, `followup/`, `transcript_quality.rs` |
| Proxy | Auth, rate limiting, OpenAI structured outputs | `backend/` |

## Engineering

### A quality gate before any network call

Whisper hallucinates on silence: `[BLANK_AUDIO]`, "thanks for watching", a single repeated "you". Sending that to a model produces confident nonsense and costs money. [`transcript_quality.rs`](frontend/src-tauri/src/transcript_quality.rs) strips non-speech markers, normalises whitespace, checks a blacklist of known hallucinations, and requires at least **15 clean characters** and **4 distinct words**. A transcript that fails never leaves the device; the job resolves as `empty`, not as an error. The same rules are mirrored in TypeScript in [`backend/src/transcriptQuality.ts`](backend/src/transcriptQuality.ts), so a client that skips the check still gets `200 {"empty": true}` instead of a hallucinated task list.

### Durable, observable generation jobs

Checkpoints and follow-ups are generated as jobs, not blocking calls. A Tauri command writes a job row to SQLite, `tokio::spawn`s the proxy request, and emits events the UI subscribes to: `*-generating`, `*-ready`, `*-empty`, `*-error`. A three-way `GenerationOutcome` keeps "nothing worth extracting" separate from "something broke". Each result stores the prompt version and model that produced it, so output can be traced back to the exact prompt. Status lives in the database (`meeting_checkpoints`, `meeting_followups`, with cascading foreign keys and a status index), not in memory.

### Zero-click follow-through

`useCheckpointAutoTrigger` and `useFollowupAutoTrigger` listen for `meeting-saved` and start generation on their own. When the meeting stops, the checkpoint card slides in with owners, tasks and due dates without anyone pressing a button.

### Contracts, not parsing

The proxy uses OpenAI **structured outputs** with `strict: true` and `additionalProperties: false` at every level, plus zod validation on the way out. A checkpoint is always `{ owner: string | null, task: string, due: string | null }`; a follow-up always has subject, recipients, body and action items. Prompts are versioned, and the version is kept in step with constants on the Rust side.

### A small, hardened proxy

[`backend/`](backend/) is a stateless Hono service with a deliberately narrow surface: `/v1/checkpoints`, `/v1/draft-followup` and `/health`.
- **Bearer auth with a constant-time compare** (`timingSafeEqual`), applied *before* the rate limiter so bad tokens cannot burn legitimate quota.
- **30 requests per IP per day**, with the threat model written down: the OpenAI spend cap is the real backstop.
- **Fail-fast config.** The server refuses to boot without `OPENAI_API_KEY` and `VRA_AGENT_API_SECRET`.
- **Nothing persisted.** Transcripts are processed and dropped.

### Compile-time secrets without breaking `cargo check`

[`build.rs`](frontend/src-tauri/build.rs) reads `frontend/src-tauri/.env` and injects values as `cargo:rustc-env`. The app reads them with `option_env!`, so the crate type-checks and builds without the secret, and only a real proxy request fails loudly if it is missing.

## Getting started

### Prerequisites

- Rust 1.77+, Node 20+ and pnpm
- Platform build tools: Xcode Command Line Tools (macOS), Visual Studio Build Tools (Windows), or the packages in [docs/building_in_linux.md](docs/building_in_linux.md)

### 1. Run the desktop app

```bash
git clone https://github.com/spak2005/nova-meet.git
cd nova-meet/frontend
pnpm install
./clean_run.sh                 # dev build with logging (Windows: clean_run_windows.bat)
```

On first launch Nova asks for microphone and screen-recording permission and downloads a Whisper model. Recording and transcription work fully offline from here.

| GPU build | Command |
|---|---|
| macOS (Metal) | `pnpm run tauri:dev:metal` |
| NVIDIA | `pnpm run tauri:dev:cuda` |
| AMD / Intel | `pnpm run tauri:dev:vulkan` |
| CPU only | `pnpm run tauri:dev:cpu` |
| Production, auto-detected | `./build-gpu.sh` |

Models: `tiny` through `large-v3-turbo`, including English-only variants; see [docs/GPU_ACCELERATION.md](docs/GPU_ACCELERATION.md).

### 2. Enable checkpoints and follow-ups (optional)

Run the proxy:

```bash
cd backend
cp .env.example .env           # set OPENAI_API_KEY and VRA_AGENT_API_SECRET (openssl rand -hex 32)
npm install
npm run dev                    # http://localhost:8787
```

Point the desktop build at it with `frontend/src-tauri/.env`:

```env
VRA_AGENT_API_SECRET=<same value as the backend>
VRA_AGENT_BACKEND_URL=http://localhost:8787
```

These are compiled in, so restart `./clean_run.sh` after changing them. For production, deploy `backend/` anywhere that runs Node 20 (it ships with Railway/Nixpacks config and a `/health` check) and set `VRA_AGENT_BACKEND_URL` to that URL.

<details>
<summary><b>Repository layout</b></summary>

<br/>

```
frontend/
├── src/                       Next.js UI: transcript view, Checkpoint and Followup cards, auto-trigger hooks
└── src-tauri/src/
    ├── audio/                 capture, VAD, mixing, recording pipeline
    ├── whisper_engine/        Whisper.cpp integration
    ├── database/              SQLite repositories (incl. checkpoints.rs, followup.rs)
    ├── checkpoints/           job runner, proxy client, types
    ├── followup/              job runner, proxy client, types
    ├── transcript_quality.rs  pre-network quality gate (unit-tested)
    └── api/                   Tauri command surface
backend/
└── src/
    ├── server.ts              Hono app, fail-fast config
    ├── middleware/            auth (constant-time), rate limit, logging
    ├── routes/                /v1/checkpoints, /v1/draft-followup
    ├── llm/                   structured-output schemas and versioned prompts
    └── transcriptQuality.ts   server-side mirror of the gate
docs/                          architecture, building, GPU matrix
```

</details>

## Privacy

Audio, recordings and transcripts are stored only on your machine (`~/Library/Application Support/Nova` on macOS, `%APPDATA%\Nova` on Windows). The only network traffic is the finished transcript, sent to the proxy you configure when checkpoints or follow-ups are generated. Without a configured proxy, Nova never calls out. Details: [PRIVACY_POLICY.md](PRIVACY_POLICY.md).

## Credits

Nova is a fork of **[Meetily](https://github.com/Zackriya-Solutions/meetily)** by **[Zackriya Solutions](https://github.com/Zackriya-Solutions)** (forked at upstream commit `91b0c09`, March 2026). Thank you to Sujith S, Mohammed Safvan and every Meetily contributor whose work this stands on.

| From Meetily | Added or changed in Nova |
|---|---|
| Tauri + Next.js desktop app | Post-meeting pipeline: checkpoints and follow-up drafting, end to end |
| Audio capture, VAD, mixing | Transcript quality gate (Rust and TypeScript) |
| Whisper.cpp engine and GPU matrix | Async job runner with persisted status and Tauri events |
| SQLite meetings and transcripts schema | Checkpoint and follow-up schema and repositories |
| Onboarding, tray, notifications, transcript recovery | Auto-trigger hooks and the Checkpoint and Followup UI |
| Build scripts and CI | The `backend/` proxy: auth, rate limiting, structured outputs |
| | A slimmer core: the multi-provider summary engine, Parakeet, the llama sidecar, the editor and the updater were removed |

Also built with [Whisper.cpp](https://github.com/ggerganov/whisper.cpp), [Screenpipe](https://github.com/mediar-ai/screenpipe) and [transcribe-rs](https://crates.io/crates/transcribe-rs).

## License

MIT. [LICENSE.md](LICENSE.md) keeps the original copyright notice, © 2024 Zackriya Solutions, as the license requires. Contributions: [CONTRIBUTING.md](CONTRIBUTING.md).

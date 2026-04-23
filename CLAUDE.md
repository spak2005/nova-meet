# CLAUDE.md

Guidance for Claude Code (claude.ai/code) when working in this repository.

## Project overview

**Nova** is a privacy-first AI meeting assistant. It is a self-contained Tauri 2 desktop app that records meetings, transcribes them with a local Whisper.cpp engine, and stores everything in a local SQLite database. Two post-meeting features (checkpoints, follow-up email drafts) call an optional OpenAI-backed proxy that lives in [backend/](backend/) of this repo.

### Key technology stack

- **Desktop app**: Tauri 2.x (Rust) + Next.js 14 + React 18
- **Audio**: Rust (`cpal`, `whisper-rs`, custom pipeline with RMS-based mixing and VAD)
- **Transcription**: Whisper.cpp, GPU-accelerated (Metal / CoreML / CUDA / Vulkan / HIPBlas / OpenBLAS)
- **Storage**: SQLite via `sqlx`, embedded in the app
- **Optional cloud proxy**: Node 20 + Hono, deployed on Railway, calls OpenAI

## Essential development commands

### Frontend (Tauri desktop app)

Location: `frontend/`

```bash
# macOS
./clean_run.sh              # dev, RUST_LOG=info
./clean_run.sh debug        # dev, RUST_LOG=debug
./clean_build.sh            # production

# Windows
clean_run_windows.bat
clean_build_windows.bat

# Manual
pnpm install
pnpm run dev                # Next.js dev server (port 3118)
pnpm run tauri:dev          # full Tauri dev
pnpm run tauri:build        # production

# GPU-specific
pnpm run tauri:dev:metal    # macOS Metal
pnpm run tauri:dev:coreml   # macOS CoreML on top of Metal
pnpm run tauri:dev:cuda     # NVIDIA
pnpm run tauri:dev:vulkan   # AMD / Intel
pnpm run tauri:dev:hipblas  # AMD ROCm
pnpm run tauri:dev:openblas # CPU-optimized BLAS
pnpm run tauri:dev:cpu      # CPU-only

# Linux auto-detect
./dev-gpu.sh
./build-gpu.sh
```

**Supported Whisper models**: `tiny`, `tiny.en`, `base`, `base.en`, `small`, `small.en`, `medium`, `medium.en`, `large-v1`, `large-v2`, `large-v3`, `large-v3-turbo`.

### Backend (optional OpenAI proxy)

Location: `backend/`

```bash
cd backend
npm install
cp .env.example .env        # fill OPENAI_API_KEY and VRA_AGENT_API_SECRET
npm run dev                 # tsx watch on http://localhost:8787
```

See [backend/README.md](backend/README.md) for the full API contract.

### Service endpoints

- Frontend dev: http://localhost:3118
- Backend dev (optional): http://localhost:8787

## High-level architecture

```
Tauri desktop app (self-contained)
  Next.js UI  <->  Rust core  <->  Whisper.cpp
         Tauri events / invoke      GPU-accelerated
                      |
                   SQLite (meetings, transcripts, checkpoints, follow-ups)
                      |
                  (opt-in)
                      |
                      v
              vra-agent-backend (Hono, stateless)
                      |
                      v
                 OpenAI API
```

### Audio pipeline (critical)

Two parallel paths off a single capture stream ([frontend/src-tauri/src/audio/pipeline.rs](frontend/src-tauri/src/audio/pipeline.rs)):

- **Recording path** — `ProfessionalAudioMixer` performs RMS-based ducking and clipping prevention on aligned mic + system audio windows and writes the mixed stream to a file via [recording_saver.rs](frontend/src-tauri/src/audio/recording_saver.rs).
- **Transcription path** — `AudioPipelineManager` applies VAD ([vad.rs](frontend/src-tauri/src/audio/vad.rs)) and forwards only speech segments to the Whisper engine, cutting Whisper load by roughly 70%.

Ring buffer mixing accumulates 50 ms windows until both mic and system have aligned data.

### Rust source layout

```
frontend/src-tauri/src/
├── lib.rs                      Tauri entry point; command registration; global flags
├── audio/                      Capture, mixing, VAD, recording
│   ├── devices/                Device discovery, platform/{windows,macos,linux}.rs
│   ├── capture/                Per-source capture streams (microphone, system, core_audio)
│   ├── pipeline.rs             Mixer + VAD orchestration
│   ├── recording_manager.rs    High-level recording coordination
│   ├── recording_commands.rs   Tauri command surface for recording
│   ├── recording_saver.rs      File writing
│   └── ...
├── whisper_engine/             Local Whisper.cpp via whisper-rs
├── database/
│   ├── manager.rs
│   └── repositories/           meeting.rs, transcript.rs, checkpoints.rs, followup.rs, setting.rs
├── checkpoints/                Post-meeting checkpoint generation (calls backend proxy)
│   ├── client.rs               HTTP client to /v1/checkpoints
│   ├── config.rs               Proxy URL, model, prompt version, limits
│   ├── generator.rs            Orchestrator invoked when a meeting ends
│   └── types.rs
├── followup/                   Follow-up email draft generation (calls backend proxy)
│   ├── client.rs               HTTP client to /v1/draft-followup
│   ├── config.rs               Proxy URL, shared bearer via option_env!
│   └── generator.rs
├── notifications/              Native OS notifications
├── tray.rs                     System tray
├── onboarding.rs               Onboarding state and model download
├── transcript_quality.rs       Heuristic that mirrors backend/src/transcriptQuality.ts
├── api/                        General Tauri command surface
├── state.rs                    Shared recording state (Arc<RwLock<...>>)
└── ...
```

**Guidelines**

- Device detection issues → `audio/devices/discovery.rs` or `audio/devices/platform/{windows,macos,linux}.rs`
- Microphone/speaker problems → `audio/devices/microphone.rs` / `speakers.rs`
- Capture issues → `audio/capture/microphone.rs` or `audio/capture/system.rs`
- Mixing/processing → `audio/pipeline.rs`
- Recording workflow → `audio/recording_manager.rs`
- Checkpoints/follow-up behavior → `checkpoints/` or `followup/` (both mirror the same client/config/generator shape)

### Rust <-> frontend communication

**Command pattern** (frontend -> Rust):

```typescript
await invoke('start_recording', {
  mic_device_name: "Built-in Microphone",
  system_device_name: "BlackHole 2ch",
  meeting_name: "Team Standup"
});
```

```rust
#[tauri::command]
async fn start_recording<R: Runtime>(
    app: AppHandle<R>,
    mic_device_name: Option<String>,
    system_device_name: Option<String>,
    meeting_name: Option<String>
) -> Result<(), String> { /* ... */ }
```

**Event pattern** (Rust -> frontend):

```rust
app.emit("transcript-update", TranscriptUpdate { /* ... */ })?;
```

```typescript
await listen<TranscriptUpdate>('transcript-update', (event) => {
  setTranscripts(prev => [...prev, event.payload]);
});
```

### Whisper model management

**Storage**:

- Development: `frontend/models/`
- Production (macOS): `~/Library/Application Support/Nova/models/`
- Production (Windows): `%APPDATA%\Nova\models\`
- Production (Linux): `~/.config/Nova/models/`

**Loading** ([frontend/src-tauri/src/whisper_engine/whisper_engine.rs](frontend/src-tauri/src/whisper_engine/whisper_engine.rs)):

```rust
pub async fn load_model(&self, model_name: &str) -> Result<()> {
    // Detects GPU at build time via Cargo features; CPU fallback always available.
}
```

### Optional cloud proxy

Two Rust modules call the proxy:

- [frontend/src-tauri/src/checkpoints/](frontend/src-tauri/src/checkpoints/) calls `POST /v1/checkpoints`
- [frontend/src-tauri/src/followup/](frontend/src-tauri/src/followup/) calls `POST /v1/draft-followup`

Both hardcode the proxy URL and shared secret via `option_env!`:

```rust
pub const PROXY_BASE_URL: &str = match option_env!("VRA_AGENT_BACKEND_URL") {
    Some(url) => url,
    None => "https://vra-agent-production.up.railway.app",
};
```

To build with a custom proxy (local dev, staging), export `VRA_AGENT_BACKEND_URL` and `VRA_AGENT_API_SECRET` before `pnpm run tauri:build`. The secret is gitignored in `frontend/src-tauri/.env`.

Both client and server run the same transcript-quality heuristic ([transcript_quality.rs](frontend/src-tauri/src/transcript_quality.rs) <-> [backend/src/transcriptQuality.ts](backend/src/transcriptQuality.ts)) and short-circuit silent/hallucinated transcripts before any network call is made. Rust unit tests in `cargo test transcript_quality` are the source of truth for parity.

## Critical development patterns

### 1. Audio buffer management

Ring buffer mixing in `pipeline.rs`:

- Mic and system audio arrive asynchronously at different rates.
- Ring buffer accumulates samples until both streams have aligned 50 ms windows.
- Professional mixing applies RMS-based ducking to prevent system audio from drowning out mic.
- Uses `VecDeque` for efficient windowed processing.

### 2. Thread safety and async boundaries

Recording state ([recording_state.rs](frontend/src-tauri/src/audio/recording_state.rs)):

```rust
pub struct RecordingState {
    is_recording: Arc<AtomicBool>,
    audio_sender: Arc<RwLock<Option<mpsc::UnboundedSender<AudioChunk>>>>,
    // ...
}
```

Use `Arc<RwLock<T>>` for shared state across async tasks, `Arc<AtomicBool>` for simple flags.

### 3. Performance-aware logging

```rust
#[cfg(debug_assertions)]
macro_rules! perf_debug { ($($arg:tt)*) => { log::debug!($($arg)*) }; }

#[cfg(not(debug_assertions))]
macro_rules! perf_debug { ($($arg:tt)*) => {}; }
```

Use `perf_debug!()` / `perf_trace!()` for hot-path logging that must be eliminated in release.

### 4. Frontend state management

React contexts (`frontend/src/contexts/`):

- `RecordingStateContext` — idle / recording / stopping / processing / saving
- `TranscriptContext` — live transcript stream + meeting title
- `ConfigContext` — user configuration + selected devices

`Sidebar/SidebarProvider` owns meetings list and global sidebar state. Pattern: Tauri command updates Rust state -> emits event -> frontend listener updates React state -> context propagates.

## Common tasks

### Adding a new audio device platform

1. Create `audio/devices/platform/{platform_name}.rs`
2. Implement device enumeration
3. Add platform-specific configuration in `audio/devices/configuration.rs`
4. Update `audio/devices/platform/mod.rs`
5. Test with `cargo check` + platform-specific device tests

### Adding a new Tauri command

```rust
#[tauri::command]
async fn my_command(arg: String) -> Result<String, String> { /* ... */ }
```

Register in `tauri::Builder::invoke_handler![...]` in [lib.rs](frontend/src-tauri/src/lib.rs), then call from the frontend with `invoke<string>('my_command', { arg: 'value' })`.

### Modifying audio pipeline behavior

Location: [frontend/src-tauri/src/audio/pipeline.rs](frontend/src-tauri/src/audio/pipeline.rs).

Key components: `AudioMixerRingBuffer`, `ProfessionalAudioMixer`, `AudioPipelineManager`.

Testing:

```bash
RUST_LOG=app_lib::audio=debug ./clean_run.sh
```

Open DevTools (`Cmd+Shift+I` / `Ctrl+Shift+I`) for real-time metrics.

## Testing and debugging

**Enable Rust logging**:

```bash
# macOS / Linux
RUST_LOG=debug ./clean_run.sh

# Windows
$env:RUST_LOG="debug"; ./clean_run_windows.bat
```

**Key audio metrics** (emitted by pipeline): buffer sizes (mic / system), mixing window count, VAD detection rate, dropped chunk warnings.

## Platform notes

- **macOS** — ScreenCaptureKit for system audio (macOS 13+), Metal + CoreML automatically enabled, requires microphone + screen recording permissions. System audio usually needs BlackHole installed.
- **Windows** — WASAPI for capture and loopback. Requires Visual Studio Build Tools with C++ workload.
- **Linux** — ALSA / PulseAudio. Requires `cmake`, `llvm`, `libomp`.

## Performance notes

- `perf_debug!()` / `perf_trace!()` are zero-cost in release.
- Batch audio metrics via `AudioMetricsBatcher` (pipeline.rs).
- Pre-allocate buffers with `AudioBufferPool` (buffer_pool.rs).
- VAD reduces Whisper load ~70%.
- Model selection: `base` / `small` for dev iteration, `medium` / `large-v3` for production quality.
- Parallel batch Whisper processing available via `whisper_engine/parallel_processor.rs`.

## Important gotchas

1. **Audio chunk size** — pipeline expects 48 kHz sample rate; resampling happens at capture time.
2. **Platform audio quirks** — ScreenCaptureKit requires macOS 13+ and screen recording permission. WASAPI exclusive mode can conflict with other apps. System audio needs a virtual device on macOS (BlackHole).
3. **Whisper model loading** — models are loaded once and cached. Changing models requires restart or manual unload/reload.
4. **File paths** — use Tauri's path APIs (`downloadDir`, etc.) for cross-platform compatibility. Never hardcode.
5. **Audio permissions** — request early. macOS needs both microphone AND screen recording for system audio.
6. **Proxy secret** — `VRA_AGENT_API_SECRET` must match between the desktop binary (baked in at build) and the deployed proxy. Rotation requires coordinated redeploy + rebuild.

## Repository conventions

- Rust error handling: `anyhow::Result`. Frontend: try/catch with user-friendly messages.
- Audio naming: "microphone" and "system" (not "input"/"output").
- Git branches: `main` stable; feature branches as `feat/*`, `fix/*`, `enhance/*`.

## Key files reference

**Coordination**

- [frontend/src-tauri/src/lib.rs](frontend/src-tauri/src/lib.rs) — Tauri entry point, command registration
- [frontend/src-tauri/src/audio/mod.rs](frontend/src-tauri/src/audio/mod.rs) — audio module exports
- [frontend/src-tauri/src/api/api.rs](frontend/src-tauri/src/api/api.rs) — API commands (meetings, transcripts, search)

**Audio**

- [frontend/src-tauri/src/audio/recording_manager.rs](frontend/src-tauri/src/audio/recording_manager.rs) — recording orchestration
- [frontend/src-tauri/src/audio/pipeline.rs](frontend/src-tauri/src/audio/pipeline.rs) — mixing + VAD
- [frontend/src-tauri/src/audio/recording_saver.rs](frontend/src-tauri/src/audio/recording_saver.rs) — file writing

**Cloud features**

- [frontend/src-tauri/src/checkpoints/](frontend/src-tauri/src/checkpoints/) — checkpoint generation client
- [frontend/src-tauri/src/followup/](frontend/src-tauri/src/followup/) — follow-up draft client
- [backend/](backend/) — Hono proxy (see [backend/README.md](backend/README.md))

**UI**

- [frontend/src/app/page.tsx](frontend/src/app/page.tsx) — main recording interface
- [frontend/src/components/Sidebar/SidebarProvider.tsx](frontend/src/components/Sidebar/SidebarProvider.tsx) — global state

**Whisper**

- [frontend/src-tauri/src/whisper_engine/whisper_engine.rs](frontend/src-tauri/src/whisper_engine/whisper_engine.rs) — model management and transcription

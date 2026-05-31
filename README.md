# Nova

**A privacy-first AI meeting assistant.**

Nova captures, transcribes, and summarizes meetings on your own machine. Audio and transcripts never leave your device. Nova is a self-contained Tauri desktop app for macOS, Windows, and Linux.

---

## Why Nova?

- **Local-first by default.** Recording, mixing, VAD, and Whisper transcription all run in-process on your device. No cloud dependency for the core flow.
- **Professional audio capture.** Microphone + system audio captured in parallel and mixed with RMS-based ducking and clipping prevention.
- **GPU-accelerated transcription.** Whisper.cpp with Metal + CoreML on Apple Silicon, CUDA/Vulkan/HIPBlas on Windows and Linux.
- **Post-meeting intelligence.** Automatic meeting checkpoints and drafted follow-up emails when you opt in to the optional cloud LLM proxy (see [Optional cloud LLM](#optional-cloud-llm)).
- **Open source.** MIT-licensed; review, fork, and self-host every piece.

## Features

- Live transcription with a virtualized transcript view
- Microphone + system audio recording with professional mixing
- Voice Activity Detection filtering before transcription (reduces Whisper load ~70%)
- GPU acceleration: Metal, CoreML, CUDA, Vulkan, HIPBlas, OpenBLAS, or CPU fallback
- Meeting checkpoints generated automatically at meeting end (optional, proxy)
- Drafted follow-up emails with subject, recipients, body, and action items (optional, proxy)
- Onboarding flow that walks through permissions and model download
- Transcript recovery on crash / unclean shutdown
- Legacy and Homebrew database import (migration from older installations)
- System tray, native notifications, editable titles, settings panel
- Bluetooth playback warning (see [BLUETOOTH_PLAYBACK_NOTICE.md](BLUETOOTH_PLAYBACK_NOTICE.md))
- SQLite storage at `~/Library/Application Support/Nova` (macOS) / `%APPDATA%\Nova` (Windows)

## System architecture

```mermaid
flowchart LR
  UI["Next.js UI (React 18)"]
  Core["Rust core (Tauri 2)"]
  Audio["Audio pipeline (cpal, VAD, mixer)"]
  Whisper["Whisper.cpp (local)"]
  DB[("SQLite")]
  subgraph cloud [Optional cloud]
    Proxy["vra-agent-backend (Hono)"]
    OpenAI["OpenAI API"]
  end
  UI <-->|"Tauri invoke/events"| Core
  Core --> Audio
  Core --> Whisper
  Core --> DB
  Core -.->|"opt-in: /v1/checkpoints, /v1/draft-followup"| Proxy
  Proxy --> OpenAI
```

For a deeper tour, see [docs/architecture.md](docs/architecture.md).

## Optional cloud LLM

Nova is local-first. Two features — **meeting checkpoints** and **drafted follow-up emails** — call an OpenAI-backed proxy because local summarization quality is not yet on par with frontier models. This is strictly opt-in behavior on the end of a meeting; live recording and transcription never touch the network.

- Code: [frontend/src-tauri/src/checkpoints/](frontend/src-tauri/src/checkpoints/) and [frontend/src-tauri/src/followup/](frontend/src-tauri/src/followup/)
- Proxy: [backend/](backend/) — a stateless Hono service that forwards requests to OpenAI. See [backend/README.md](backend/README.md) for the contract.
- What is sent: `{ meetingId, title, transcript }`. The proxy does not persist anything. Transcripts obviously full of silence or Whisper hallucinations are short-circuited locally and never leave the device.
- How to avoid it entirely: do not use the checkpoints / follow-up features, or build from source without the backend URL / secret set.

## Installation

Release assets are published on GitHub. If you are building from source, see [Building from source](#building-from-source).

### macOS

1. Download the latest `.dmg` from the Releases page.
2. Open the `.dmg`, drag **Nova** into `Applications`, and launch it.
3. Grant microphone and screen recording permissions when prompted.

### Windows

1. Download the latest `x64-setup.exe` from the Releases page.
2. Run the installer.

### Linux

Linux builds are produced from source. See [docs/building_in_linux.md](docs/building_in_linux.md).

Quick start:

```bash
git clone <this-repo-url>
cd nova/frontend
pnpm install
./build-gpu.sh
```

## Building from source

Full guide: [docs/BUILDING.md](docs/BUILDING.md). Quick version:

```bash
cd frontend
pnpm install

# macOS / Linux
./clean_run.sh            # dev with info logging
./build-gpu.sh            # production build with auto-detected GPU features

# Windows
clean_run_windows.bat
clean_build_windows.bat
```

GPU-specific dev builds:

```bash
pnpm run tauri:dev:metal    # macOS Metal
pnpm run tauri:dev:cuda     # NVIDIA CUDA
pnpm run tauri:dev:vulkan   # AMD / Intel Vulkan
pnpm run tauri:dev:cpu      # CPU-only
```

See [docs/GPU_ACCELERATION.md](docs/GPU_ACCELERATION.md) for the full GPU matrix.

## Repository layout

```
.
├── frontend/                  Tauri desktop app (Next.js UI + Rust core)
│   ├── src/                   React UI
│   └── src-tauri/src/         Rust subsystems
│       ├── audio/             Capture, VAD, mixing, recording pipeline
│       ├── whisper_engine/    Local Whisper.cpp integration
│       ├── database/          SQLite repositories and migrations
│       ├── checkpoints/       Post-meeting checkpoint generation (optional proxy)
│       ├── followup/          Follow-up email drafting (optional proxy)
│       ├── notifications/     Native OS notifications
│       ├── tray.rs            System tray
│       └── api/               Tauri command surface
├── backend/                   vra-agent-backend (Hono OpenAI proxy, Railway-deployed)
├── docs/                      Architecture, build, GPU docs
├── scripts/                   Update manifest + helpers
└── README.md                  You are here
```

## Supported Whisper models

`tiny`, `tiny.en`, `base`, `base.en`, `small`, `small.en`, `medium`, `medium.en`, `large-v1`, `large-v2`, `large-v3`, `large-v3-turbo`.

Models are downloaded on first use and stored at `~/Library/Application Support/Nova/models/` (macOS) or `%APPDATA%\Nova\models\` (Windows).

## Privacy

See [PRIVACY_POLICY.md](PRIVACY_POLICY.md). Short version: audio, recordings, and transcripts stay on device. Only the optional checkpoints / follow-up features talk to the proxy, and only with your explicit action.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT. See [LICENSE.md](LICENSE.md).

## Acknowledgments

- Original project: [Meetily by Zackriya Solutions](https://github.com/Zackriya-Solutions/meetily)
- [Whisper.cpp](https://github.com/ggerganov/whisper.cpp)
- [Screenpipe](https://github.com/mediar-ai/screenpipe)
- [transcribe-rs](https://crates.io/crates/transcribe-rs)

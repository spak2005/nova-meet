# Nova — frontend

The Nova desktop app: a Tauri 2 application with a Next.js 14 UI and a Rust core that handles audio, transcription, storage, and (optionally) cloud-backed post-meeting features.

## Features

- Real-time microphone + system audio recording with professional mixing (RMS ducking, clipping prevention)
- Live transcription using Whisper.cpp running locally (Metal / CoreML / CUDA / Vulkan / HIPBlas / OpenBLAS / CPU)
- Voice Activity Detection filtering before transcription
- Post-meeting checkpoints and drafted follow-up emails (optional, calls the [backend/](../backend/) proxy)
- Onboarding flow (permissions, model download)
- Transcript recovery on crash
- Legacy / Homebrew database import
- System tray, native notifications, Bluetooth playback warning
- SQLite storage at `~/Library/Application Support/Nova/` (macOS) / `%APPDATA%\Nova\` (Windows) / `~/.config/Nova/` (Linux)

## Prerequisites

### macOS

- Node.js 18+
- Rust stable ([rustup](https://rustup.rs))
- pnpm 8+
- Xcode Command Line Tools
- CMake 3.5+ (`brew install cmake`)

### Windows

- Node.js 18+
- Rust stable
- pnpm 8+
- Visual Studio Build Tools with **Desktop development with C++** workload
- CMake 3.5+

### Linux

See [../docs/building_in_linux.md](../docs/building_in_linux.md).

## Project structure

```
frontend/
├── src/                     Next.js 14 + React 18 UI
│   ├── app/                 Route pages (main, meeting-details, notes, settings)
│   ├── components/          Recording controls, transcript views, onboarding, DB import, etc.
│   ├── contexts/            Recording, transcript, config contexts
│   ├── hooks/               Recording lifecycle + permission hooks
│   └── services/            IndexedDB service and others
├── src-tauri/               Rust core
│   ├── src/                 audio/, whisper_engine/, database/, checkpoints/, followup/, ...
│   ├── migrations/          SQLite schema migrations
│   └── tauri.conf.json      Tauri config (product name "nova")
├── scripts/                 Build helpers (tauri-auto, GPU auto-detect)
├── models/                  Whisper models (downloaded on first use)
└── package.json
```

## Installation

### macOS

```bash
# Toolchain
brew install node pnpm cmake
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
xcode-select --install

# Clone and install
git clone <this-repo-url>
cd <repo>/frontend
pnpm install
```

### Windows

```powershell
# Install Node.js, Rust, pnpm, VS Build Tools, and CMake first.
git clone <this-repo-url>
cd <repo>\frontend
pnpm install
```

## Running the app

### macOS

```bash
./clean_run.sh              # dev, RUST_LOG=info
./clean_run.sh debug        # dev, RUST_LOG=debug
./clean_run.sh trace        # dev, RUST_LOG=trace
./clean_build.sh            # production
```

### Windows

```cmd
clean_run_windows.bat
clean_build_windows.bat
```

### Manual

```bash
pnpm run tauri:dev          # full Tauri dev
pnpm run tauri:build        # production
pnpm run dev                # Next.js only (port 3118)
```

### GPU-specific builds

```bash
pnpm run tauri:dev:metal
pnpm run tauri:dev:coreml
pnpm run tauri:dev:cuda
pnpm run tauri:dev:vulkan
pnpm run tauri:dev:hipblas
pnpm run tauri:dev:openblas
pnpm run tauri:dev:cpu
```

See [../docs/GPU_ACCELERATION.md](../docs/GPU_ACCELERATION.md).

## Whisper transcription

- Runs entirely in-process via `whisper-rs` (no separate binary).
- Models downloaded on first use from Hugging Face.
- Supported: `tiny`, `tiny.en`, `base`, `base.en`, `small`, `small.en`, `medium`, `medium.en`, `large-v1`, `large-v2`, `large-v3`, `large-v3-turbo`.

## Optional cloud features

The checkpoints and follow-up features call the stateless [../backend/](../backend/) proxy. To build with these features wired up:

```bash
export VRA_AGENT_BACKEND_URL=https://your-proxy.example.com
export VRA_AGENT_API_SECRET=<matching-secret>
pnpm run tauri:build
```

Left unset, those env vars compile fine but calls fail at runtime with a pointed error. The rest of the app is unaffected.

## Development

### Frontend (Next.js)

- `src/` — React 18 + Tailwind + Radix UI
- Run UI only: `pnpm run dev` (port 3118)

### Rust core (Tauri)

- `src-tauri/src/` — audio, whisper_engine, database, checkpoints, followup, notifications, tray
- Run full dev: `pnpm run tauri:dev` (or `clean_run.sh`)

## Troubleshooting

### macOS

- Make scripts executable: `chmod +x clean_run.sh clean_build.sh`
- Grant microphone **and** screen recording permissions in System Settings > Privacy & Security for the app to capture system audio.
- System audio capture needs a virtual device installed (e.g. BlackHole).

### Windows

- Build errors usually indicate VS Build Tools with the C++ workload isn't installed.
- Check Windows privacy settings for microphone access.
- If the app fails to start, try running Command Prompt as administrator.

## Contributing

See [../CONTRIBUTING.md](../CONTRIBUTING.md).

## License

MIT — see [../LICENSE.md](../LICENSE.md).

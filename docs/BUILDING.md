# Building Nova from source

This guide covers building Nova from source on macOS, Windows, and Linux. Nova is a Tauri 2 app; Whisper.cpp is linked into the Tauri binary through `whisper-rs` — there is no separate sidecar to build.

All commands run from the `frontend/` directory unless noted.

## Prerequisites (all platforms)

- **Node.js** 18 or later
- **pnpm** 8 or later (`npm install -g pnpm`)
- **Rust** stable toolchain (install via [rustup](https://rustup.rs))
- **CMake** 3.5 or later (required by whisper.cpp)

## macOS

```bash
# Install toolchain
brew install cmake node pnpm
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
xcode-select --install

# Build
cd frontend
pnpm install
pnpm run tauri:dev          # development (hot reload)
pnpm run tauri:build        # production
```

Metal + CoreML acceleration is on by default on Apple Silicon. The provided convenience scripts [frontend/clean_run.sh](../frontend/clean_run.sh) and [frontend/clean_build.sh](../frontend/clean_build.sh) do a clean install and set `RUST_LOG`:

```bash
./clean_run.sh              # dev, RUST_LOG=info
./clean_run.sh debug        # dev, RUST_LOG=debug
./clean_build.sh            # production build
```

## Windows

Prerequisites:

- [Node.js](https://nodejs.org/)
- [Rust](https://www.rust-lang.org/tools/install)
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the **Desktop development with C++** workload
- [CMake](https://cmake.org/download/)

```powershell
cd frontend
pnpm install
pnpm run tauri:dev
pnpm run tauri:build
```

Convenience scripts [frontend/clean_run_windows.bat](../frontend/clean_run_windows.bat) and [frontend/clean_build_windows.bat](../frontend/clean_build_windows.bat) match the macOS scripts.

By default the Windows build is CPU-only; see [GPU_ACCELERATION.md](GPU_ACCELERATION.md) to enable CUDA or Vulkan.

## Linux

The full Linux guide — including GPU setup for CUDA, ROCm, and Vulkan — lives in [building_in_linux.md](building_in_linux.md). Summary:

```bash
# Ubuntu / Debian
sudo apt update
sudo apt install build-essential cmake git

cd frontend
pnpm install
./dev-gpu.sh                # development, auto-detects GPU
./build-gpu.sh              # production, auto-detects GPU
```

The `*-gpu.sh` scripts run `scripts/auto-detect-gpu.js`, export `TAURI_GPU_FEATURE`, and then call `pnpm run tauri:dev` / `tauri:build`. There is no `llama-helper` sidecar step.

## GPU feature flags

GPU acceleration is selected at build time via Cargo features. The npm scripts wrap this:

```bash
pnpm run tauri:dev:metal       # macOS Metal
pnpm run tauri:dev:coreml      # macOS CoreML on top of Metal
pnpm run tauri:dev:cuda        # NVIDIA CUDA
pnpm run tauri:dev:vulkan      # AMD / Intel Vulkan
pnpm run tauri:dev:hipblas     # AMD ROCm (Linux)
pnpm run tauri:dev:openblas    # CPU-optimized BLAS
pnpm run tauri:dev:cpu         # CPU-only
```

`pnpm run tauri:build:*` variants exist for each of the above.

Full backend matrix and environment variables: [GPU_ACCELERATION.md](GPU_ACCELERATION.md).

## Optional: cloud LLM features

Nova's checkpoints and follow-up-email features call a small Hono proxy at [backend/](../backend/). To build Nova with those features wired up, set two compile-time environment variables before `pnpm run tauri:build`:

```bash
export VRA_AGENT_BACKEND_URL=https://your-proxy.example.com
export VRA_AGENT_API_SECRET=<matching-secret-from-backend>
```

Both are `option_env!` reads in the Rust code, so leaving them unset compiles fine — the affected features just fail at runtime with a clear error. For local iteration, run the proxy with `cd backend && npm run dev` and point `VRA_AGENT_BACKEND_URL` at `http://localhost:8787`.

## Build output

| Platform | Output path |
| -------- | ----------- |
| macOS | `frontend/src-tauri/target/release/bundle/dmg/Nova_<version>_aarch64.dmg` |
| Windows | `frontend/src-tauri/target/release/bundle/nsis/Nova_<version>_x64-setup.exe` |
| Linux (AppImage) | `frontend/src-tauri/target/release/bundle/appimage/Nova_<version>_amd64.AppImage` |

CI release artifacts may currently be published under legacy filenames while the workflow is updated.

## Troubleshooting

- **CMake too old**: Nova requires CMake ≥ 3.5. `clean_run.sh` checks this automatically on macOS via Homebrew.
- **CUDA toolkit not found**: Install `nvidia-cuda-toolkit` (Linux) or the CUDA Toolkit (Windows). `nvcc --version` must resolve.
- **Vulkan detected but missing deps**: Both `VULKAN_SDK` and `BLAS_INCLUDE_DIRS` must be set. See [GPU_ACCELERATION.md](GPU_ACCELERATION.md).
- **AppImage symbols stripped**: `build-gpu.sh` already sets `NO_STRIP=true` to avoid this; run the script rather than invoking tauri directly if you hit it.

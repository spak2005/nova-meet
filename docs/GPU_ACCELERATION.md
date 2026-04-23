# GPU acceleration

Nova uses [`whisper-rs`](https://crates.io/crates/whisper-rs) (a Rust wrapper around [whisper.cpp](https://github.com/ggerganov/whisper.cpp)) and selects the Whisper backend at build time via Cargo features. GPU acceleration typically gives a 3-10x speedup over CPU depending on the backend.

## Supported backends

| Backend | Cargo feature | Platforms |
| ------- | ------------- | --------- |
| Metal | `metal` | macOS (Apple Silicon, modern Intel Macs) |
| Core ML | `coreml` | macOS (Apple Silicon, layered on top of Metal) |
| CUDA | `cuda` | Windows, Linux (NVIDIA GPUs) |
| Vulkan | `vulkan` | Windows, Linux (NVIDIA, AMD, Intel) |
| HIPBlas (ROCm) | `hipblas` | Linux (AMD GPUs) |
| OpenBLAS | `openblas` | CPU-optimized, any platform |
| CPU | — | Always available, fallback |

## Automatic detection

The convenience scripts [frontend/build-gpu.sh](../frontend/build-gpu.sh) and [frontend/dev-gpu.sh](../frontend/dev-gpu.sh) call `scripts/auto-detect-gpu.js`, pick the best backend for the host, export `TAURI_GPU_FEATURE`, and then run `pnpm run tauri:dev` or `tauri:build`.

Detection priority:

1. CUDA (NVIDIA + toolkit)
2. Metal (Apple)
3. HIPBlas (AMD + ROCm)
4. Vulkan (GPU + Vulkan SDK + BLAS)
5. OpenBLAS (BLAS headers present)
6. CPU

If nothing matches, the app falls back to CPU-only.

## Manual selection

Use the dedicated npm scripts to force a backend without editing anything:

```bash
pnpm run tauri:dev:metal       # macOS Metal
pnpm run tauri:dev:coreml      # macOS CoreML (on top of Metal)
pnpm run tauri:dev:cuda        # NVIDIA CUDA
pnpm run tauri:dev:vulkan      # AMD / Intel Vulkan
pnpm run tauri:dev:hipblas     # AMD ROCm
pnpm run tauri:dev:openblas    # CPU-optimized BLAS
pnpm run tauri:dev:cpu         # CPU-only
```

`pnpm run tauri:build:*` variants produce release builds with the same flags.

Or override detection in the shell scripts:

```bash
TAURI_GPU_FEATURE=cuda ./build-gpu.sh
TAURI_GPU_FEATURE="" ./build-gpu.sh    # force CPU-only
```

## Manual Cargo feature editing

If you need to hardcode a backend into `Cargo.toml` (for example for a custom CI image), edit the `[features]` section of [frontend/src-tauri/Cargo.toml](../frontend/src-tauri/Cargo.toml):

```toml
[features]
default = ["cuda"]
cuda = ["whisper-rs/cuda"]
# ... other features
```

Then run a plain `pnpm run tauri:build`.

## Platform notes

### macOS

Metal + CoreML are enabled automatically. No toolchain setup beyond the standard Xcode Command Line Tools.

### Linux

See [building_in_linux.md](building_in_linux.md) for the full SDK setup guide (CUDA toolkit, Vulkan SDK + BLAS, ROCm).

### Windows

Install the CUDA Toolkit from NVIDIA or the Vulkan SDK from LunarG, then build with the matching flag:

```powershell
pnpm run tauri:build:cuda
pnpm run tauri:build:vulkan
```

Drivers alone aren't enough — you need the development SDK.

# Building Nova on Linux

This guide covers building Nova on Linux with automatic GPU acceleration. The build scripts detect your hardware and pick the best Whisper backend automatically.

For macOS and Windows, see [BUILDING.md](BUILDING.md).

---

## Quick start

### 1. Install basic dependencies

```bash
# Ubuntu / Debian
sudo apt update
sudo apt install build-essential cmake git

# Fedora / RHEL
sudo dnf install gcc-c++ cmake git

# Arch Linux
sudo pacman -S base-devel cmake git
```

You also need Node.js 18+, pnpm 8+, and a stable Rust toolchain (install via [rustup](https://rustup.rs)).

### 2. Build and run

From the repo root or from `frontend/`:

```bash
cd frontend
pnpm install

./dev-gpu.sh                # development with hot reload
./build-gpu.sh              # production build
```

That's it. Both scripts detect your GPU and forward the right Cargo feature flag to `pnpm run tauri:dev` / `tauri:build`. There is no separate sidecar to build.

What the scripts detect automatically:

- NVIDIA GPU with CUDA toolkit → `--features cuda`
- AMD GPU with ROCm → `--features hipblas`
- Any GPU with Vulkan SDK + BLAS headers → `--features vulkan`
- `BLAS_INCLUDE_DIRS` set → `--features openblas`
- Nothing detected → CPU-only

---

## How auto-detection works

Both `dev-gpu.sh` and `build-gpu.sh` follow the same flow:

1. Resolve the `frontend/` directory (works from repo root or from inside `frontend/`)
2. Pick a package manager (`pnpm` preferred, else `npm`)
3. Run `scripts/auto-detect-gpu.js` to decide the feature flag (skipped if `TAURI_GPU_FEATURE` is already set)
4. Export `TAURI_GPU_FEATURE` and `NO_STRIP=true`
5. Call `pnpm run tauri:dev` or `tauri:build`

### Detection priority

| Priority | Hardware | What it checks | Result |
| -------- | -------- | -------------- | ------ |
| 1 | NVIDIA CUDA | `nvidia-smi` exists and (`CUDA_PATH` or `nvcc`) | `--features cuda` |
| 2 | AMD ROCm | `rocm-smi` exists and (`ROCM_PATH` or `hipcc`) | `--features hipblas` |
| 3 | Vulkan | `vulkaninfo` exists and `VULKAN_SDK` and `BLAS_INCLUDE_DIRS` | `--features vulkan` |
| 4 | OpenBLAS | `BLAS_INCLUDE_DIRS` set | `--features openblas` |
| 5 | CPU-only | none of the above | no feature flag |

**Key insight**: having GPU drivers is not enough. You need the development SDK (CUDA toolkit, ROCm, or Vulkan SDK) for the corresponding feature to be enabled.

---

## GPU setup guides

### NVIDIA CUDA

Prerequisites: NVIDIA GPU with compute capability 5.0+. Check with:

```bash
nvidia-smi --query-gpu=compute_cap --format=csv
```

Install the toolkit and build:

```bash
# Ubuntu / Debian (CUDA 12.x)
sudo apt install nvidia-driver-550 nvidia-cuda-toolkit

# Verify
nvidia-smi
nvcc --version

# Build (adjust architecture for your GPU; RTX 3080 = 86, GTX 1080 = 61, etc.)
CMAKE_CUDA_ARCHITECTURES=75 \
CMAKE_CUDA_STANDARD=17 \
CMAKE_POSITION_INDEPENDENT_CODE=ON \
./build-gpu.sh
```

Flag reference:

- `CMAKE_CUDA_ARCHITECTURES`: optimizes for your specific GPU
- `CMAKE_CUDA_STANDARD=17`: ensures C++17 compatibility
- `CMAKE_POSITION_INDEPENDENT_CODE=ON`: fixes linking issues on modern systems

### Vulkan (NVIDIA, AMD, Intel)

```bash
# Ubuntu / Debian
sudo apt install vulkan-sdk libopenblas-dev

# Fedora
sudo dnf install vulkan-devel openblas-devel

# Arch
sudo pacman -S vulkan-devel openblas

# Environment (add to ~/.bashrc or ~/.zshrc)
export VULKAN_SDK=/usr
export BLAS_INCLUDE_DIRS=/usr/include/x86_64-linux-gnu

./build-gpu.sh
```

### AMD ROCm

Prerequisites: AMD GPU with ROCm support (RX 5000+, Radeon VII, etc.).

```bash
# Ubuntu / Debian (see https://rocm.docs.amd.com for the official repo setup)
sudo apt install rocm-smi hipcc
export ROCM_PATH=/opt/rocm

# Verify
rocm-smi
hipcc --version

./build-gpu.sh
```

---

## Manual feature override

Force a specific feature via `TAURI_GPU_FEATURE`:

```bash
TAURI_GPU_FEATURE=cuda ./build-gpu.sh
TAURI_GPU_FEATURE=vulkan ./build-gpu.sh
TAURI_GPU_FEATURE=hipblas ./build-gpu.sh
TAURI_GPU_FEATURE=openblas ./build-gpu.sh
TAURI_GPU_FEATURE="" ./build-gpu.sh   # force CPU-only
```

---

## Build output

```
frontend/src-tauri/target/release/bundle/appimage/Nova_<version>_amd64.AppImage
```

---

## Feature matrix

| Mode | Cargo feature | Requirements | Speedup (rough) |
| ---- | ------------- | ------------ | --------------- |
| CUDA | `cuda` | `nvidia-smi` and (`CUDA_PATH` or `nvcc`) | 5-10x |
| ROCm | `hipblas` | `rocm-smi` and (`ROCM_PATH` or `hipcc`) | 4-8x |
| Vulkan | `vulkan` | `vulkaninfo` and `VULKAN_SDK` and `BLAS_INCLUDE_DIRS` | 3-6x |
| OpenBLAS | `openblas` | `BLAS_INCLUDE_DIRS` | 1.5-2x |
| CPU | none | none | 1x (baseline) |

## Environment variables reference

| Variable | Purpose | Example |
| -------- | ------- | ------- |
| `CUDA_PATH` | CUDA installation directory | `/usr/local/cuda` |
| `ROCM_PATH` | ROCm installation directory | `/opt/rocm` |
| `VULKAN_SDK` | Vulkan SDK directory | `/usr` |
| `BLAS_INCLUDE_DIRS` | BLAS headers location | `/usr/include/x86_64-linux-gnu` |
| `CMAKE_CUDA_ARCHITECTURES` | GPU compute capability | `75` (compute 7.5) |
| `CMAKE_CUDA_STANDARD` | C++ standard for CUDA | `17` |
| `CMAKE_POSITION_INDEPENDENT_CODE` | Enable PIC for linking | `ON` |
| `NO_STRIP` | Prevent symbol stripping (AppImage) | `true` |
| `TAURI_GPU_FEATURE` | Override auto-detected backend | `cuda`, `vulkan`, etc. |
| `VRA_AGENT_BACKEND_URL` | Optional: proxy URL for checkpoints / follow-up | `https://your-proxy.example.com` |
| `VRA_AGENT_API_SECRET` | Optional: shared bearer token for the proxy | output of `openssl rand -hex 32` |

---

## Troubleshooting

- **CUDA toolkit not found**: install `nvidia-cuda-toolkit` or set `CUDA_PATH`; verify `nvcc --version`.
- **Vulkan detected but missing dependencies**: set both `VULKAN_SDK` and `BLAS_INCLUDE_DIRS`.
- **AppImage build stripping symbols**: already handled by `build-gpu.sh` (`NO_STRIP=true`). If you ran tauri directly, re-run via the script.
- **Build works but no GPU acceleration**: read the detection output from `build-gpu.sh`. Drivers alone aren't enough; you need the development SDK.

# DXA VFA Attach (native)

Windows (and Linux) desktop client for the same Orthanc workflow as the web form in [`DXAPDFProcessor/`](../DXAPDFProcessor/):

1. Find studies with `POST {base_url}{find_path}` (`/tools/find` by default).
2. Pick a study.
3. Attach a VFA JPEG with `POST {base_url}{create_path}` (`/orthanc/tools/create-dicom` by default), using the same secondary-capture tags as the web client.

The UI is [GPUI](https://www.gpui.rs/) 0.2.2 (the same GPU toolkit as Zed): a Win32 + Direct3D window on Windows, X11/Wayland + Vulkan on Linux. The study list virtualizes, so only the visible rows are drawn.

## Configure

The window shows the config file it will write. Typical Windows location, if the folder beside the exe is not writable:

`%APPDATA%\dxapdfprocessor\config.toml`

A copy next to `dxapdfprocessor.exe` is used when that file already exists or the folder is writable. `DXA_CONFIG` overrides the path.

Fields:

| Key | Web client equivalent |
| --- | --- |
| `base_url` | `http://` + `VITE_API` |
| `find_path` | `/tools/find` |
| `create_path` | `/orthanc/tools/create-dicom` |
| `find_username` / `find_password` | Basic auth on find |
| `create_username` / `create_password` | Basic auth on create-dicom |
| `timeout_secs` | whole-request timeout, including the upload |

Point `base_url` at a raw Orthanc (often port 8042) and set `create_path` to `/tools/create-dicom`. The default create path matches the web client, which posts through the `/orthanc` prefix.

See [`config.example.toml`](config.example.toml).

## Build on Windows

Install the [MSVC C++ build tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) and stable Rust, then from this directory:

```powershell
cargo build --release -p dxapdfprocessor
```

The executable is `target\release\dxapdfprocessor.exe`. Copy `config.toml` beside it if you want a portable layout.

Release builds on Windows use the Windows subsystem (no console window). A panic is appended to `dxapdfprocessor.log` next to the config file.

## Build on Linux

System packages: `libxkbcommon-dev`, `libxkbcommon-x11-dev`, `libwayland-dev`, Vulkan loader + an ICD (lavapipe is enough to try the window).

```bash
cargo build --release -p dxapdfprocessor
cargo test -p dxa-core
./target/release/dxapdfprocessor
```

## What is faster, and what is not

The attach call is one HTTP POST of a base64 JPEG inside JSON. Orthanc and the network dominate that time. This client does not make that round trip 100 times faster.

What it does change:

- JPEG to data-URL is one buffer plus SIMD base64 (`base64` crate), then the JSON body is copied in with `extend_from_slice` because that alphabet needs no escaping.
- Encode and upload run on a background thread. The window keeps drawing.
- The HTTP client keeps a connection pool to the Orthanc host.
- The study list draws only the rows on screen.

`cargo run --release -p dxa-core --bin encode-bench` prints encode throughput. One release run on an 8 MiB buffer, next to Node `Buffer.toString('base64')` plus `JSON.stringify` of the same data URL:

| Step | Time |
| --- | --- |
| Rust data-URL encode | 6.79 ms (1178 MiB/s) |
| Rust JSON body | 10.36 ms |
| Rust total before the socket | 17 ms |
| Node base64 | 4.89 ms |
| Node `JSON.stringify` | 43.09 ms |
| Node total before the socket | 48 ms |
| Naive 3-byte base64 concat | 70.96 ms (10.5× the fast encode) |

That is about 2.8× on the CPU payload versus Node, and Node's base64 is slightly faster. `FileReader.readAsDataURL` in Chromium is native code too. The POST to Orthanc is the same body either way.

The web app stays the air-gapped Docker release. This crate is the workstation client.

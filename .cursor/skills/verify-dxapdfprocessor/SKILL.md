---
name: verify-dxapdfprocessor
description: "Drive the DXA VFA Attach GPUI window on X11 and prove a user action from the screenshot and the config file. Use when changing native/app UI, save/load, or the study list, or when /maintain-verification-skill says this map is stale."
---

# Verify DXA VFA Attach

Primary surface: the native GPUI window titled `DXA VFA Attach` (`native/app`). The Vite app under `DXAPDFProcessor/` is a second surface. Do not drive it from this skill.

This skill was executed on Linux X11 with lavapipe. Windows Win32 automation was not run. On Windows the same binary is `dxapdfprocessor.exe`, but `drive.py` stops if `DISPLAY` or `xdotool` is missing.

## Launch

From the repo root:

```bash
python3 .cursor/skills/verify-dxapdfprocessor/drive.py launch
```

Ready means a window named `DXA VFA Attach` belongs to the pid this command started, and tesseract reads `8042` in a screenshot of that window. The default Base URL is `http://127.0.0.1:8042`.

The helper builds `native/target/debug/dxapdfprocessor`, then starts it in tmux session `dxa-verify-<id>`. `DXA_CONFIG` points at `/tmp/dxa-verify-<id>/config.toml`. Set that variable before the process starts. The app caches the config path in a `OnceLock` on first use, which the panic hook does at startup.

Stand-in steps this Linux run needed. A Windows desktop will not do these:

- `DISPLAY` defaults to `:1`.
- `XDG_RUNTIME_DIR` is a `0700` directory under the run dir.
- If `/dev/dri` is missing and `/usr/share/vulkan/icd.d/lvp_icd.json` exists, the helper sets `VK_DRIVER_FILES` and `VK_ICD_FILENAMES` to that lavapipe ICD. There is no GPU.
- tmux uses `-f /exec-daemon/tmux.portal.conf` when that file exists.
- White text on the blue buttons is invisible to tesseract. Button clicks use the accent color, not OCR.

Launch refuses to start a second window while the pid in `proof/active-run.json` is alive. Two instances can coexist only with two different `DXA_CONFIG` values and two recorded window ids. This helper does not do that.

## Doctor

```bash
python3 .cursor/skills/verify-dxapdfprocessor/drive.py doctor
```

Passes only when all of these are true:

- the recorded pid is alive
- `/proc/<pid>/exe` is the recorded binary
- `/proc/<pid>/environ` contains `DXA_CONFIG=` the recorded path
- `xdotool getwindowname` on the recorded window id is `DXA VFA Attach`

Doctor does not click.

## Drive

```bash
python3 .cursor/skills/verify-dxapdfprocessor/drive.py drive save-connection
```

That is the only scripted journey. It drives the window this run launched.

Handles, in the order the helper uses them:

1. Screenshot the window with `ffmpeg` (`x11grab` of the `xwininfo` rectangle).
2. Tesseract TSV: the word that starts with `http` is the Base URL field. OCR often reads the colon as `)`.
3. Drag across that word. `cmd-a` in GPUI is the Super key (X11 Mod4) on Linux, and Super opens the desktop menu, so the helper does not send it. Typing replaces the dragged selection.
4. The typed URL is `http://127.0.0.1:9999`.
5. The rightmost connected blob of accent blue near RGB(37, 99, 235) in the upper half of the window is **Save connection**. On this layout that blob sits on the same row as Today / 7 days / 14 days / 60 days / All / Load studies.
6. Click that blob with absolute screen coordinates (`window origin + blob center`).

Proof is the config file, not the OCR of the field. `base_url` must be `http://127.0.0.1:9999` and the file must not still contain `http://127.0.0.1:8042`.

## Evidence

Artifacts go to `.cursor/skills/verify-dxapdfprocessor/proof/save-connection/`:

- `before.png` — window before the edit
- `typed.png` — window after the URL is typed, before Save
- `after.png` — window after Save
- `config.toml` — copy of the file the process wrote
- `result.txt` — feature id, entry point, `ok`, and the config text

The journey clicks the real button and types into the real field. It does not call the save function directly. The side effect is the toml on disk.

## Cleanup

```bash
python3 .cursor/skills/verify-dxapdfprocessor/drive.py cleanup
```

Sends SIGTERM, then SIGKILL, to the recorded pid only. Kills that tmux session. Deletes `/tmp/dxa-verify-<id>/`. Deletes `proof/active-run.json`. Does not delete `proof/save-connection/`.

After cleanup, `proof/save-connection/config.toml` must still exist. A cleanup that removes it is a failed proof.

## Helpers

`drive.py` is the harness. It is invoked as `python3 .cursor/skills/verify-dxapdfprocessor/drive.py <launch|doctor|drive save-connection|cleanup>`.

Feature recipes live in [features/README.md](features/README.md). Only `save-connection` has a helper command. The other feature files name the user path and the unmet precondition. Do not report those as verified.

A proof of `save-connection` was captured on this machine, then cleanup ran, and `proof/save-connection/` was still present. That directory is gitignored.

Keep this map current with `/maintain-verification-skill`.

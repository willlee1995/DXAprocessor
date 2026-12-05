# Save connection

Save connection writes the endpoint, both paths, and both login pairs into the config file the window was started with.

## Sub-features

- `save-base-url` replaces the Base URL and writes `base_url` to the toml.
- `save-paths` writes Find path and Create DICOM path.
- `save-logins` writes the find pair and the create pair.
- `save-status` shows `Saved` plus the config path on the status line.

## How to get to it (user POV)

- Edit Base URL, Find path, Create DICOM path, Find user, Find password, Create user, or Create password.
- Choose the `Save connection` button on the row with Today, 7 days, 14 days, 60 days, All, and Load studies.

## Driving it with drive.py

Preconditions:

- `python3 .cursor/skills/verify-dxapdfprocessor/drive.py doctor` prints `ok`.
- The Base URL field still shows a word that starts with `http`.

- **Replace Base URL and save.** Run `python3 .cursor/skills/verify-dxapdfprocessor/drive.py drive save-connection`. The helper drags across the `http` word, types `http://127.0.0.1:9999`, and clicks the rightmost upper accent-blue blob. `proof/save-connection/config.toml` contains `base_url = "http://127.0.0.1:9999"` and does not contain `http://127.0.0.1:8042`. `result.txt` has `ok=True`.

## Gotchas

- Tesseract misses `Save connection`. Click the blue blob. Do not wait for the button words.
- `ctrl+a` does not select the field. GPUI `cmd-a` is Super on this X11 build, and Super opens the desktop menu. Drag the URL text.
- A click that lands in the middle of the URL inserts text instead of replacing it. The proof is the toml, not the screenshot OCR.
- `DXA_CONFIG` is read once at process start. Changing it after launch does not move the file this button writes.
- Save strips comments. `timeout_secs` is not on the form and is written back. `0` is stored as `1`.
- Passwords are in the toml. The example config ships with empty passwords. Do not put a real password in a proof you commit.

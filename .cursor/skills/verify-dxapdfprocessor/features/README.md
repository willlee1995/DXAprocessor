# DXA VFA Attach verification map

This directory is the maintained source for verifying the user-facing behavior of the DXA VFA Attach window. Read the index before driving the app, then use the matching feature file as the recipe.

## Baseline preconditions

- Launch with `python3 .cursor/skills/verify-dxapdfprocessor/drive.py launch`.
- The helper sets `DXA_CONFIG` to `/tmp/dxa-verify-<id>/config.toml` before the process starts.
- `python3 .cursor/skills/verify-dxapdfprocessor/drive.py doctor` must pass before any click.
- Never drive a window this run did not start.
- The default Base URL on first launch is `http://127.0.0.1:8042`.

## Driving conventions

- Start every recipe from the baseline window unless its preconditions say otherwise.
- Text fields are the tesseract word that starts with `http`, or a field label's neighboring box. Blue buttons are accent-color blobs, not OCR text. Tesseract does not read white-on-blue.
- Treat every command as literal.
- The only implemented helper journey is `drive.py drive save-connection`.
- Do not remove `proof/` during cleanup.

## Proof and skip reporting

- Capture the user action and the resulting state, not only the final screen.
- Save proof is `before.png`, `typed.png`, `after.png`, and the written `config.toml`.
- Record the feature id and the entry point in `result.txt`.
- Report an unreachable path with the attempted command and the unmet precondition.
- Do not report a skipped entry point as verified through a different path.

## Feature entry contract

Each feature file starts with an H1 title and one paragraph describing the user-visible behavior. It then uses exactly four H2 sections in this order.

1. `Sub-features` lists short IDs with one line for each behavior.
2. `How to get to it (user POV)` lists every user entry point.
3. `Driving it with drive.py` starts with `Preconditions:` and uses labeled bullets that pair each user action with an exact command and observable result.
4. `Gotchas` lists traps that can waste or invalidate a verification run.

## Features

- [Save connection](./save-connection.md) types a Base URL and writes it to the config file.
- [Load studies](./load-studies.md) asks Orthanc for studies in the selected date window.
- [Filter studies](./filter-studies.md) narrows the loaded list by accession, patient id, or name.
- [Date window](./date-window.md) chooses Today, 7 days, 14 days, 60 days, or All before a load.
- [Attach JPEG](./attach-jpeg.md) sends the chosen JPEG to the selected study.

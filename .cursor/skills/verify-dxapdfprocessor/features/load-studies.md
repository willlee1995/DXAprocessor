# Load studies

Load studies asks Orthanc for studies in the selected date window and lists each one as patient name, patient id, and accession number.

## Sub-features

- `load-today` loads the default Today window.
- `load-status` replaces the hint with `Loaded N studies in M ms`.
- `load-empty` shows `Loaded 0 studies in M ms` and `0 shown · No study selected`.
- `load-error` shows the Orthanc error on the status line when the server cannot be reached.

## How to get to it (user POV)

- Set the Orthanc URL, then choose `Load studies` on the date-chip row.

## Driving it with drive.py

Preconditions:

- Doctor passes.
- An Orthanc server answers at the saved Base URL with the saved find path and find login. This verification machine has no Orthanc.

- **Load.** There is no `drive.py drive load-studies` command. Do not report this feature verified. A future command must click `Load studies` (the accent-blue blob immediately left of Save connection) and wait until the status line is `Loaded N studies in` or an error string. `Set the Orthanc URL, then load studies.` means the click did not run.

## Gotchas

- No Orthanc on this machine. A journey that needs studies fails here. Record that precondition. Do not seed a fake list.
- The list is empty until Load finishes. The row under the list reads `0 shown · No study selected` before the first successful load.
- Find uses `POST {base}{find_path}` with Level `Study`, Query `StudyDate`, and Expand true. All omits `StudyDate`.
- The web `*` date option is not a window in this app. All is the open window.

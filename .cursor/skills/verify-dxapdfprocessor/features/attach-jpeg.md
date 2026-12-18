# Attach JPEG

Attach JPEG reads a `.jpg` or `.jpeg` file and posts it to Orthanc as a secondary-capture instance under the selected study.

## Sub-features

- `attach-need-study` shows `Select a study first` when no row is selected.
- `attach-need-file` shows `Choose a JPEG` when the path is empty.
- `attach-browse` fills the VFA JPEG field from the file picker.
- `attach-done` shows `Attached in` with encode and upload times.

## How to get to it (user POV)

- Load studies and choose a row.
- Choose `Browse` and pick a JPEG, or type a path in `VFA JPEG`.
- Choose `Attach JPEG`.

## Driving it with drive.py

Preconditions:

- Doctor passes.
- A study row is selected. This machine has no Orthanc, so no row can be loaded.
- The path is a real `.jpg` or `.jpeg` that starts with the JPEG marker `FF D8`.

- **Attach.** There is no `drive.py drive attach-jpeg` command. Do not report this feature verified. A future command must select a row, set the path, click `Attach JPEG` (the rightmost accent-blue blob on the bottom row, to the right of Browse), and wait for `Attached in` or an error on the status line.

## Gotchas

- Attach without a selected study fails before any network call. The status is `Select a study first`.
- A png, a wrong extension, or a file that does not start with `FF D8` is rejected before upload.
- The button stays busy until the request returns. A second click during `Reading JPEG and attaching…` is the double-attach race. This map does not prove that race.
- Browse uses the GPUI file picker. Scripting that dialog is a separate journey.

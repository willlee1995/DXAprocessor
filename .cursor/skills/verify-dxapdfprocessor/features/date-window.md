# Date window

The date chips choose which StudyDate range the next Load studies request uses. They do not load by themselves.

## Sub-features

- `window-today` is the default chip. It queries today's local date.
- `window-7` queries the last 7 days.
- `window-14` queries the last 14 days.
- `window-60` queries the last 60 days.
- `window-all` omits StudyDate.

## How to get to it (user POV)

- Choose `Today`, `7 days`, `14 days`, `60 days`, or `All` on the row above Filter.
- Then choose `Load studies`.

## Driving it with drive.py

Preconditions:

- Doctor passes.
- Orthanc is reachable. This machine has no Orthanc.

- **Change window.** There is no `drive.py drive date-window` command. Do not report this feature verified. A future command must click a chip, then Load studies, and the status line must change. The selected chip is the accent-blue one on the left of that row. Today starts selected.

## Gotchas

- Clicking a chip does not refresh the list. The proof is the load that follows the click.
- All is not the web app's `*` option. That web option is broken and is not copied.
- Today uses the machine's local date.

# Filter studies

Filter studies narrows the list already loaded. It matches accession, patient id, or patient name. It does not call Orthanc again.

## Sub-features

- `filter-match` hides rows whose label does not contain the query.
- `filter-clear` restores the loaded rows when the field is emptied.
- `filter-count` updates the `N shown` line to the visible count.

## How to get to it (user POV)

- Load studies first.
- Type in the field labeled `Filter`, whose placeholder is `Accession, patient id, or name`.

## Driving it with drive.py

Preconditions:

- Doctor passes.
- Load studies has already put at least two rows in the list. This machine has no Orthanc, so that precondition is unmet.

- **Filter.** There is no `drive.py drive filter-studies` command. Do not report this feature verified. A future command must type into Filter and show that `N shown` drops, then clear the field and show the loaded count again.

## Gotchas

- Filtering an empty list stays at `0 shown`. That does not prove the filter.
- The match is the lowercase study label, which is `{PatientName} {PatientID} {AccessionNumber}`.
- Filter does not reload. A date-window change is invisible until Load studies.

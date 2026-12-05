---
name: formal-dicom-body
description: "Bounded check that every create-dicom body is either an error or JSON for the study and JPEG that were passed in. Use when changing native/core/src/encode.rs, create_dicom_body, jpeg_bytes_to_data_url, or json_string_content, and when /maintain-formal-verification-skill says this check is stale."
---

# DICOM body check

Every body returned by `create_dicom_body` is either an error, or JSON whose Parent is the study id, whose Content is the JPEG data URL, whose Force is true, and whose tags match the web form. A body that names a different study, or that is not JSON, would attach a VFA image to the wrong study or store an instance Orthanc cannot read.

The check calls the real functions in `native/core/src/encode.rs`. It is not a hand model. Kani and Creusot are not installed here. A bounded exhaustive run of the real functions is the check that runs.

## Run

From `native/`:

```bash
cargo run --release -p dxa-core --bin check-dicom-body
```

Pass prints one line:

```text
ok parents=16525 payloads=65799 crafted=5
```

Exit 0. Anything else is a failure. A failure prints `counterexample:` and exits 1.

## Bounds

- Every ASCII parent of length 0, 1, and 2 (128 values per character), each paired with the data URL for bytes `FF D8 FF D9`.
- A 64-character parent of `A`, with `"`, `\`, NUL, or `0x1F` placed at the start, the middle, or the end.
- Every payload of length 0, 1, and 2 (256 values per byte) through `jpeg_bytes_to_data_url`, then `create_dicom_body` with parent `study-1`.
- Payload lengths 3, 4, 5, 6, 64, and 1000, mixing `FF`, `00`, a quote byte, a backslash byte, and `0xA5`.
- Crafted URLs: the JPEG prefix plus a quote, a backslash, or U+0001; a PNG data URL; the bare JPEG prefix with no base64.

On `Ok`, the bytes must parse as JSON and all of these must match the inputs:

- `Parent`
- `Content`
- `Force` is true
- `Tags.Modality` is `SC`
- `Tags.ImageType` is `DERIVED\SECONDARY`
- `Tags.InstanceNumber` is `1`
- `Tags.SeriesDescription` is `VFA Report`
- `Tags.SOPClassUID` is `1.2.840.10008.5.1.4.1.1.7`
- `Tags.ConversionType` is `WSD`
- `Tags.Laterality` is empty

On `Err`, the case passes. Rejecting a quote, a backslash, or a byte below `0x20` is safe. The current code does that instead of escaping.

## What a failure means

The checker calls `create_dicom_body` and `jpeg_bytes_to_data_url`. A counterexample names the parent or the payload and the JSON mismatch. That is a bug in those functions.

A modeling error is a tag the checker demands that the web form does not send. Compare the `TAGS` constant in `create_dicom_body` with the web create-dicom body before changing the checker. Do not weaken the property to make a counterexample disappear. Do not change product code unless the user asks.

## Seen failing

Deleting the `json_string_content(parent)` bail in `create_dicom_body` makes the checker exit 1. The counterexample is a parent of a NUL byte: the function returns a body that is not JSON, because the NUL is written raw into the string. Restore `native/core/src/encode.rs` with `git checkout -- core/src/encode.rs` from `native/` and rerun. The pass line must return.

## Out of scope

- The network, and whether Orthanc accepts the study id.
- `read_vfa_jpeg` file checks.
- The UI `busy` flag. A second Attach click while `Reading JPEG and attaching…` is showing can start a second post. That race is a separate target. This check does not cover it.

## Coverage

| File | Functions |
| --- | --- |
| `native/core/src/encode.rs` | `jpeg_bytes_to_data_url`, `create_dicom_body`, `json_string_content` |
| `native/core/src/bin/check_dicom_body.rs` | the checker |

Sync commit: `ac8f267c477b50d12886f15330122f63eac43b0c`

Move the sync commit forward only after you confirm that this skill still describes the code at the new commit. A change to `encode.rs` after the sync commit means this check needs another look.

Bring the check back in line with `/maintain-formal-verification-skill`.

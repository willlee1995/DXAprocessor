//! Bounded check of the create-dicom body.
//!
//! Every ASCII parent of length 0, 1, or 2, and every JPEG payload of length
//! 0, 1, or 2, goes through the real functions. A longer parent with a quote,
//! backslash, or control byte at each end is included too. Success means the
//! bytes parse as JSON whose Parent, Content, and secondary-capture tags are
//! exactly what was passed in. Anything the function returns must be that
//! document or an error. It must not return a body that parses as a different
//! study or a different image.

use std::process::ExitCode;

use base64::Engine;
use dxa_core::encode::{create_dicom_body, jpeg_bytes_to_data_url};
use serde_json::Value;

const PREFIX: &str = "data:image/jpeg;base64,";

fn main() -> ExitCode {
    match check_all() {
        Ok(stats) => {
            println!(
                "ok parents={} payloads={} crafted={}",
                stats.parents, stats.payloads, stats.crafted
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("counterexample: {err}");
            ExitCode::from(1)
        }
    }
}

struct Stats {
    parents: u64,
    payloads: u64,
    crafted: u64,
}

fn check_all() -> Result<Stats, String> {
    let safe_url = jpeg_bytes_to_data_url(&[0xFF, 0xD8, 0xFF, 0xD9]);
    let mut parents = 0u64;
    for len in 0..=2 {
        for parent in ascii_strings(len) {
            check_parent(&parent, &safe_url)?;
            parents += 1;
        }
    }
    let long = "A".repeat(64);
    for raw in [b'"', b'\\', 0x00, 0x1F] {
        let bad = raw as char;
        for parent in [
            format!("{bad}{long}"),
            format!("{}{bad}{}", &long[..32], &long[32..]),
            format!("{long}{bad}"),
        ] {
            check_parent(&parent, &safe_url)?;
            parents += 1;
        }
    }

    let mut payloads = 0u64;
    for len in 0..=2 {
        for payload in byte_strings(len) {
            check_payload(&payload)?;
            payloads += 1;
        }
    }
    for payload in padding_edges() {
        check_payload(&payload)?;
        payloads += 1;
    }

    let mut crafted = 0u64;
    for url in [
        format!("{PREFIX}abc\"def"),
        format!("{PREFIX}abc\\def"),
        format!("{PREFIX}abc\u{0001}def"),
        "data:image/png;base64,aaaa".to_string(),
        PREFIX.to_string(),
    ] {
        check_parent("study-1", &url)?;
        crafted += 1;
    }

    Ok(Stats {
        parents,
        payloads,
        crafted,
    })
}

fn check_payload(bytes: &[u8]) -> Result<(), String> {
    let url = jpeg_bytes_to_data_url(bytes);
    if !url.starts_with(PREFIX) {
        return Err(format!(
            "payload len {} missing data-url prefix",
            bytes.len()
        ));
    }
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(url.trim_start_matches(PREFIX))
        .map_err(|err| format!("payload len {} base64: {err}", bytes.len()))?;
    if decoded != bytes {
        return Err(format!(
            "payload len {} round-trip mismatch (decoded {})",
            bytes.len(),
            decoded.len()
        ));
    }
    check_parent("study-1", &url)
}

fn check_parent(parent: &str, data_url: &str) -> Result<(), String> {
    let body = match create_dicom_body(parent, data_url) {
        Ok(body) => body,
        Err(_) => return Ok(()),
    };
    let value: Value = serde_json::from_slice(&body).map_err(|err| {
        format!(
            "parent {parent:?} returned a body that is not JSON ({err}); first bytes {}",
            preview(&body)
        )
    })?;
    let got_parent = value.get("Parent").and_then(Value::as_str);
    if got_parent != Some(parent) {
        return Err(format!("parent {parent:?} parsed as Parent={got_parent:?}"));
    }
    if value.get("Content").and_then(Value::as_str) != Some(data_url) {
        return Err(format!("parent {parent:?} Content is not the data URL"));
    }
    if value.get("Force") != Some(&Value::Bool(true)) {
        return Err(format!("parent {parent:?} Force is not true"));
    }
    let tags = value
        .get("Tags")
        .ok_or_else(|| format!("parent {parent:?} has no Tags"))?;
    for (key, expected) in [
        ("Modality", "SC"),
        ("ImageType", "DERIVED\\SECONDARY"),
        ("InstanceNumber", "1"),
        ("SeriesDescription", "VFA Report"),
        ("SOPClassUID", "1.2.840.10008.5.1.4.1.1.7"),
        ("ConversionType", "WSD"),
        ("Laterality", ""),
    ] {
        let got = tags.get(key).and_then(Value::as_str);
        if got != Some(expected) {
            return Err(format!("parent {parent:?} Tags.{key}={got:?}"));
        }
    }
    Ok(())
}

fn ascii_strings(len: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for _ in 0..len {
        let mut next = Vec::with_capacity(out.len() * 128);
        for prefix in out {
            for byte in 0u8..128 {
                let mut owned = prefix.clone();
                owned.push(byte as char);
                next.push(owned);
            }
        }
        out = next;
    }
    if len == 0 {
        vec![String::new()]
    } else {
        out.into_iter().filter(|s| s.len() == len).collect()
    }
}

fn byte_strings(len: usize) -> Vec<Vec<u8>> {
    let mut out = vec![Vec::new()];
    for _ in 0..len {
        let mut next = Vec::with_capacity(out.len() * 256);
        for prefix in out {
            for byte in 0u8..=255 {
                let mut owned = prefix.clone();
                owned.push(byte);
                next.push(owned);
            }
        }
        out = next;
    }
    if len == 0 {
        vec![Vec::new()]
    } else {
        out.into_iter().filter(|s| s.len() == len).collect()
    }
}

fn padding_edges() -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for len in [3usize, 4, 5, 6, 64, 1000] {
        let mut bytes = vec![0u8; len];
        for (i, byte) in bytes.iter_mut().enumerate() {
            *byte = match i % 5 {
                0 => 0xFF,
                1 => 0x00,
                2 => b'"',
                3 => b'\\',
                _ => 0xA5,
            };
        }
        out.push(bytes);
    }
    out
}

fn preview(body: &[u8]) -> String {
    let end = body.len().min(80);
    String::from_utf8_lossy(&body[..end]).into_owned()
}

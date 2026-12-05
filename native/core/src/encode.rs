use anyhow::{bail, Result};
use base64::Engine;
use std::path::Path;

const DATA_URL_PREFIX: &str = "data:image/jpeg;base64,";

/// One allocation: prefix plus padded base64. The alphabet is JSON-safe.
pub fn jpeg_bytes_to_data_url(bytes: &[u8]) -> String {
    let engine = base64::engine::general_purpose::STANDARD;
    let encoded_len = bytes.len().div_ceil(3) * 4;
    let mut out = String::with_capacity(DATA_URL_PREFIX.len() + encoded_len);
    out.push_str(DATA_URL_PREFIX);
    engine.encode_string(bytes, &mut out);
    out
}

/// Orthanc `/tools/create-dicom` body. Same tags as the web client.
///
/// Base64 and Orthanc study ids do not need JSON escaping, so the body is
/// written with `extend_from_slice` instead of scanning the payload.
pub fn create_dicom_body(parent: &str, data_url: &str) -> Result<Vec<u8>> {
    if !json_string_content(parent) {
        bail!("study id contains characters that are not safe inside a JSON string");
    }
    if !data_url.starts_with(DATA_URL_PREFIX) || !json_string_content(data_url) {
        bail!("JPEG data URL contains characters that are not safe inside a JSON string");
    }

    const TAGS: &str = concat!(
        "\",\"Tags\":{",
        "\"Modality\":\"SC\",",
        "\"ImageType\":\"DERIVED\\\\SECONDARY\",",
        "\"InstanceNumber\":\"1\",",
        "\"SeriesDescription\":\"VFA Report\",",
        "\"SOPClassUID\":\"1.2.840.10008.5.1.4.1.1.7\",",
        "\"ConversionType\":\"WSD\",",
        "\"Laterality\":\"\"",
        "},\"Force\":true,\"Content\":\""
    );

    let mut body = Vec::with_capacity(11 + parent.len() + TAGS.len() + data_url.len() + 2);
    body.extend_from_slice(br#"{"Parent":""#);
    body.extend_from_slice(parent.as_bytes());
    body.extend_from_slice(TAGS.as_bytes());
    body.extend_from_slice(data_url.as_bytes());
    body.extend_from_slice(br#""}"#);
    Ok(body)
}

fn json_string_content(value: &str) -> bool {
    value
        .bytes()
        .all(|byte| byte >= 0x20 && byte != b'"' && byte != b'\\')
}

pub fn read_vfa_jpeg(path: &Path) -> Result<Vec<u8>> {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != "jpg" && ext != "jpeg" {
        bail!("choose a .jpg or .jpeg file");
    }
    let bytes = std::fs::read(path)?;
    if bytes.len() < 3 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        bail!("file does not start with a JPEG marker");
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn data_url_round_trips() {
        let bytes = [0xFFu8, 0xD8, 0x00, 0x01, 0x02, 0x7F, 0x80];
        let url = jpeg_bytes_to_data_url(&bytes);
        let encoded = url.strip_prefix(DATA_URL_PREFIX).unwrap();
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .unwrap();
        assert_eq!(decoded, bytes);
    }

    #[test]
    fn create_body_matches_web_tags() {
        let url = jpeg_bytes_to_data_url(&[0xFF, 0xD8, 0xFF]);
        let body = create_dicom_body("abc-123", &url).unwrap();
        let value: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["Parent"], "abc-123");
        assert_eq!(value["Force"], true);
        assert_eq!(value["Tags"]["Modality"], "SC");
        assert_eq!(value["Tags"]["ImageType"], "DERIVED\\SECONDARY");
        assert_eq!(value["Tags"]["SOPClassUID"], "1.2.840.10008.5.1.4.1.1.7");
        assert_eq!(value["Tags"]["ConversionType"], "WSD");
        assert_eq!(value["Tags"]["SeriesDescription"], "VFA Report");
        assert_eq!(value["Content"], url);
    }

    #[test]
    fn rejects_quote_in_study_id() {
        let url = jpeg_bytes_to_data_url(&[0xFF, 0xD8]);
        assert!(create_dicom_body("bad\"id", &url).is_err());
    }

    #[test]
    fn one_megabyte_body_parses() {
        let bytes = vec![0xA5u8; 1024 * 1024];
        let url = jpeg_bytes_to_data_url(&bytes);
        let body = create_dicom_body("study", &url).unwrap();
        let value: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["Content"].as_str().unwrap(), url);
    }
}

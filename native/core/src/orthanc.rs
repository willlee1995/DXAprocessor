use crate::config::AppConfig;
use crate::dates::{self, StudyWindow};
use crate::encode::{create_dicom_body, jpeg_bytes_to_data_url, read_vfa_jpeg};
use anyhow::{anyhow, bail, Context, Result};
use base64::Engine;
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct OrthancClient {
    http: reqwest::blocking::Client,
}

impl OrthancClient {
    pub fn new(timeout: Duration) -> Result<Self> {
        let http = reqwest::blocking::Client::builder()
            .timeout(timeout)
            .connect_timeout(Duration::from_secs(10))
            .pool_idle_timeout(Duration::from_secs(90))
            .pool_max_idle_per_host(4)
            .tcp_nodelay(true)
            .user_agent(concat!(
                "dxapdfprocessor-native/",
                env!("CARGO_PKG_VERSION")
            ))
            .build()
            .context("build HTTP client")?;
        Ok(Self { http })
    }
}

#[derive(Clone, Debug)]
pub struct Study {
    pub id: String,
    pub label: String,
    pub label_lower: String,
}

#[derive(Debug)]
pub struct AttachTiming {
    pub encode: Duration,
    pub upload: Duration,
    pub orthanc_id: String,
}

pub fn find_studies(
    client: &OrthancClient,
    config: &AppConfig,
    window: StudyWindow,
) -> Result<Vec<Study>> {
    let url = join_endpoint(&config.base_url, &config.find_path)?;
    let mut query = serde_json::Map::new();
    if let Some(study_date) = dates::study_date_query(window, dates::local_today()) {
        query.insert("StudyDate".into(), json!(study_date));
    }
    let body = serde_json::to_vec(&json!({
        "Level": "Study",
        "Query": query,
        "Expand": true,
    }))?;
    let text = post_json(
        client,
        &url,
        &config.find_username,
        &config.find_password,
        body,
    )?;
    let mut studies = parse_studies(&text)?;
    studies.sort_by(|left, right| left.label.cmp(&right.label));
    Ok(studies)
}

pub fn attach_jpeg(
    client: &OrthancClient,
    config: &AppConfig,
    study_id: &str,
    jpeg_path: &Path,
) -> Result<AttachTiming> {
    let url = join_endpoint(&config.base_url, &config.create_path)?;
    let encode_started = Instant::now();
    let bytes = read_vfa_jpeg(jpeg_path)?;
    let data_url = jpeg_bytes_to_data_url(&bytes);
    let body = create_dicom_body(study_id, &data_url)?;
    let encode = encode_started.elapsed();

    let upload_started = Instant::now();
    let text = post_json(
        client,
        &url,
        &config.create_username,
        &config.create_password,
        body,
    )?;
    let upload = upload_started.elapsed();
    Ok(AttachTiming {
        encode,
        upload,
        orthanc_id: response_id(&text),
    })
}

pub fn join_endpoint(base: &str, path: &str) -> Result<String> {
    let base = base.trim().trim_end_matches('/');
    if !(base.starts_with("http://") || base.starts_with("https://")) {
        bail!("base URL must start with http:// or https://");
    }
    if base.bytes().any(|byte| byte.is_ascii_whitespace()) {
        bail!("base URL contains whitespace");
    }
    let path = path.trim();
    if path.is_empty() {
        bail!("endpoint path is empty");
    }
    if path.starts_with('/') {
        Ok(format!("{base}{path}"))
    } else {
        Ok(format!("{base}/{path}"))
    }
}

pub fn parse_studies(text: &str) -> Result<Vec<Study>> {
    let value: Value = serde_json::from_str(text).context("Orthanc find response was not JSON")?;
    let rows = value.as_array().ok_or_else(|| {
        anyhow!(
            "Orthanc find did not return a study list: {}",
            truncate(text, 400)
        )
    })?;
    let mut studies = Vec::with_capacity(rows.len());
    for row in rows {
        let parsed: RawStudy = serde_json::from_value(row.clone())
            .with_context(|| format!("study row: {}", truncate(&row.to_string(), 240)))?;
        studies.push(parsed.into_study());
    }
    Ok(studies)
}

fn post_json(
    client: &OrthancClient,
    url: &str,
    username: &str,
    password: &str,
    body: Vec<u8>,
) -> Result<String> {
    let mut request = client
        .http
        .post(url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json");
    if !username.is_empty() || !password.is_empty() {
        request = request.header("Authorization", basic_header(username, password));
    }
    let response = request
        .body(body)
        .send()
        .with_context(|| format!("POST {url}"))?;
    let status = response.status();
    let text = response.text().context("read Orthanc response")?;
    if !status.is_success() {
        bail!("Orthanc HTTP {status} from {url}: {}", truncate(&text, 400));
    }
    Ok(text)
}

fn basic_header(username: &str, password: &str) -> String {
    let token = base64::engine::general_purpose::STANDARD.encode(format!("{username}:{password}"));
    format!("Basic {token}")
}

fn response_id(text: &str) -> String {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|value| value.get("ID").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_default()
}

fn truncate(text: &str, max: usize) -> String {
    let mut shortened = String::new();
    for (index, ch) in text.chars().enumerate() {
        if index >= max {
            shortened.push('…');
            break;
        }
        shortened.push(ch);
    }
    shortened
}

#[derive(Debug, Deserialize)]
struct RawStudy {
    #[serde(rename = "ID")]
    id: String,
    #[serde(
        rename = "PatientMainDicomTags",
        default,
        deserialize_with = "null_default"
    )]
    patient: MaybeTags,
    #[serde(rename = "MainDicomTags", default, deserialize_with = "null_default")]
    main: MaybeTags,
}

fn null_default<'de, D, T>(deserializer: D) -> std::result::Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Debug, Default, Deserialize)]
struct MaybeTags {
    #[serde(rename = "PatientName", default)]
    patient_name: Option<String>,
    #[serde(rename = "PatientID", default)]
    patient_id: Option<String>,
    #[serde(rename = "AccessionNumber", default)]
    accession: Option<String>,
}

impl RawStudy {
    fn into_study(self) -> Study {
        let name = self.patient.patient_name.unwrap_or_default();
        let patient_id = self.patient.patient_id.unwrap_or_default();
        let accession = self.main.accession.unwrap_or_default();
        let label = format!("{name}  {patient_id}  {accession}");
        let label_lower = label.to_lowercase();
        Study {
            id: self.id,
            label,
            label_lower,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_proxy_paths_used_by_the_web_client() {
        assert_eq!(
            join_endpoint("http://pacs.example/", "/tools/find").unwrap(),
            "http://pacs.example/tools/find"
        );
        assert_eq!(
            join_endpoint("http://pacs.example", "orthanc/tools/create-dicom").unwrap(),
            "http://pacs.example/orthanc/tools/create-dicom"
        );
    }

    #[test]
    fn rejects_bare_host() {
        assert!(join_endpoint("pacs.example", "/tools/find").is_err());
    }

    #[test]
    fn parses_expanded_find_payload() {
        let text = r#"[
            {
                "ID": "study-2",
                "PatientMainDicomTags": {"PatientName": "Lee^Ada", "PatientID": "P2"},
                "MainDicomTags": {"AccessionNumber": "A2"}
            },
            {
                "ID": "study-1",
                "PatientMainDicomTags": null,
                "MainDicomTags": {"AccessionNumber": "A1"}
            }
        ]"#;
        let studies = parse_studies(text).unwrap();
        assert_eq!(studies.len(), 2);
        assert_eq!(studies[0].id, "study-2");
        assert_eq!(studies[0].label, "Lee^Ada  P2  A2");
        assert!(studies[0].label_lower.contains("lee^ada"));
        assert_eq!(studies[1].label, "    A1");
    }

    #[test]
    fn object_error_is_not_a_study_list() {
        let err = parse_studies(r#"{"HttpError":"Bad request"}"#).unwrap_err();
        assert!(err.to_string().contains("study list"));
    }
}

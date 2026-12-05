use dxa_core::encode::{create_dicom_body, jpeg_bytes_to_data_url};
use std::time::Instant;

fn main() {
    let bytes = vec![0xA5u8; 8 * 1024 * 1024];

    let started = Instant::now();
    let url = jpeg_bytes_to_data_url(&bytes);
    let encode = started.elapsed();

    let started = Instant::now();
    let body = create_dicom_body("bench-study", &url).expect("body");
    let json = started.elapsed();

    let started = Instant::now();
    let naive = naive_chunk_concat(&bytes);
    let naive_elapsed = started.elapsed();

    let mebibytes = bytes.len() as f64 / (1024.0 * 1024.0);
    let encode_ms = elapsed_ms(encode);
    println!(
        "fast encode  {mebibytes:.0} MiB in {encode_ms:.2} ms ({:.0} MiB/s)",
        mebibytes / encode.as_secs_f64()
    );
    println!(
        "json body    {} MiB in {:.2} ms",
        body.len() as f64 / (1024.0 * 1024.0),
        elapsed_ms(json)
    );
    println!(
        "naive concat {mebibytes:.0} MiB in {:.2} ms ({:.1}x slower than fast encode)",
        elapsed_ms(naive_elapsed),
        naive_elapsed.as_secs_f64() / encode.as_secs_f64()
    );
    assert_eq!(naive.len(), url.len());
    let _ = naive;
}

fn elapsed_ms(duration: std::time::Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

/// Byte-at-a-time base64 appended with `push_str` on a fresh chunk string.
/// This is the cost of an unoptimized string builder, not Chrome's FileReader.
fn naive_chunk_concat(bytes: &[u8]) -> String {
    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;
    let mut out = String::from("data:image/jpeg;base64,");
    for chunk in bytes.chunks(3) {
        out.push_str(&engine.encode(chunk));
    }
    out
}

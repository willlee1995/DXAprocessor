fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.contains("windows") {
        let _ = embed_resource::compile("windows/dxapdfprocessor.rc", embed_resource::NONE);
    }
}

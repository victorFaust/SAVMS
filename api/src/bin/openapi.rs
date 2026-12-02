//! Prints the OpenAPI document. Regenerate openapi/openapi.json after changing any endpoint.
//! Usage: cargo run --bin savms-openapi > openapi/openapi.json

fn main() {
    let spec = savms::http::openapi();
    println!(
        "{}",
        serde_json::to_string_pretty(&spec).expect("openapi serializes")
    );
}

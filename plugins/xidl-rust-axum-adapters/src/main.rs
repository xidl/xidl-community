use xidl_rust_axum_adapters::RustAxumAdaptersPlugin;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    xidlc::jsonrpc::serve_stdio(RustAxumAdaptersPlugin)?;
    Ok(())
}

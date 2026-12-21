use xidl_typescript_rest_adapters::TypescriptRestAdaptersPlugin;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    xidlc::jsonrpc::serve_stdio(TypescriptRestAdaptersPlugin)?;
    Ok(())
}

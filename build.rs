fn main() {
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/glyphwave.ico");
        println!("cargo:rerun-if-changed=Cargo.toml");
        winresource::WindowsResource::new()
            .set_icon("assets/glyphwave.ico")
            .set("ProductName", "GlyphWave")
            .set("FileDescription", "GlyphWave")
            .compile()
            .expect("embed GlyphWave icon and version");
    }
}

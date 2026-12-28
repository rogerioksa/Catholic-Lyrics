fn main() {
    println!("cargo:rerun-if-changed=assets/brand/app-icon.ico");

    let rustc_version = std::process::Command::new("rustc")
        .arg("-V")
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "desconhecida".to_string());
    println!("cargo:rustc-env=RUSTC_VERSION={rustc_version}");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winres::WindowsResource::new();
        resource
            .set_icon("assets/brand/app-icon.ico")
            .set("ProductName", "Catholic Lyrics")
            .set(
                "FileDescription",
                "Catholic Lyrics - letras e apresentações para celebrações",
            )
            .set("OriginalFilename", "catholic-lyrics.exe")
            .set("FileVersion", env!("CARGO_PKG_VERSION"))
            .set("ProductVersion", env!("CARGO_PKG_VERSION"));
        resource
            .compile()
            .expect("Não foi possível adicionar recursos ao executável Catholic Lyrics");
    }
}

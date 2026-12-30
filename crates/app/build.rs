//! Embeds the icon and version details into the Windows executable.

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    // The target, not the machine doing the build, decides.
    if std::env::var_os("CARGO_CFG_TARGET_OS").is_some_and(|os| os == "windows") {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("../../assets/icon.ico")
            .set("ProductName", "Photogon")
            .set("FileDescription", "Photogon image editor")
            .set(
                "LegalCopyright",
                "Copyright (C) 2026 Lulu005DEV. GNU GPL version 3.",
            );
        resource.compile()?;
    }
    Ok(())
}

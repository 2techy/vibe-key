fn main() {
    reactor_setup::as_self_contained();

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let version = std::env::var("CARGO_PKG_VERSION").expect("package version is missing");
        let numeric_version = windows_version(&version);
        winresource::WindowsResource::new()
            .set("FileDescription", "VibeKey")
            .set("ProductName", "VibeKey")
            .set("FileVersion", &version)
            .set("ProductVersion", &version)
            .set("InternalName", "VibeKey")
            .set("OriginalFilename", "vibekey-windows.exe")
            .set_version_info(winresource::VersionInfo::FILEVERSION, numeric_version)
            .set_version_info(winresource::VersionInfo::PRODUCTVERSION, numeric_version)
            .set(
                "LegalCopyright",
                "Copyright (C) 2026 2Techy. All rights reserved.",
            )
            .set_icon_with_id("../../assets/icons/app.ico", "1")
            .set_icon_with_id("../../assets/icons/tray-fluent-v-on-dark.ico", "2")
            .set_icon_with_id("../../assets/icons/tray-fluent-e-on-dark.ico", "3")
            .set_icon_with_id("../../assets/icons/tray-classic-v.ico", "4")
            .set_icon_with_id("../../assets/icons/tray-classic-e.ico", "5")
            .set_icon_with_id("../../assets/icons/tray-logo.ico", "6")
            .set_icon_with_id("../../assets/icons/tray-fluent-v-on-light.ico", "7")
            .set_icon_with_id("../../assets/icons/tray-fluent-e-on-light.ico", "8")
            .compile()
            .expect("failed to compile Windows application resources");
    }

    println!("cargo:rerun-if-changed=../../assets/icons/app.ico");
    println!("cargo:rerun-if-changed=../../assets/icons/tray-fluent-v-on-dark.ico");
    println!("cargo:rerun-if-changed=../../assets/icons/tray-fluent-e-on-dark.ico");
    println!("cargo:rerun-if-changed=../../assets/icons/tray-fluent-v-on-light.ico");
    println!("cargo:rerun-if-changed=../../assets/icons/tray-fluent-e-on-light.ico");
    println!("cargo:rerun-if-changed=../../assets/icons/tray-classic-v.ico");
    println!("cargo:rerun-if-changed=../../assets/icons/tray-classic-e.ico");
    println!("cargo:rerun-if-changed=../../assets/icons/tray-logo.ico");
}

fn windows_version(version: &str) -> u64 {
    let mut parts = version.split('.').map(|part| {
        part.parse::<u16>()
            .expect("package version components must fit Windows version fields")
    });
    let major = parts
        .next()
        .expect("package version needs a major component") as u64;
    let minor = parts
        .next()
        .expect("package version needs a minor component") as u64;
    let patch = parts
        .next()
        .expect("package version needs a patch component") as u64;
    assert!(
        parts.next().is_none(),
        "package version must be MAJOR.MINOR.PATCH"
    );
    (major << 48) | (minor << 32) | (patch << 16)
}

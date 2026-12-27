fn main() {
    println!("cargo:rerun-if-changed=package.json");
    println!("cargo:rerun-if-changed=native/app.manifest");
    println!("cargo:rerun-if-changed=src/ui/assets/modeltide.ico");
    let package: serde_json::Value = serde_json::from_str(include_str!("package.json")).unwrap();
    let version = package["version"].as_str().unwrap();
    println!("cargo:rustc-env=MODELTIDE_VERSION={version}");
    winresource::WindowsResource::new()
        .set_icon("src/ui/assets/modeltide.ico")
        .set_manifest_file("native/app.manifest")
        .set("ProductName", "ModelTide")
        .set("FileDescription", "ModelTide")
        .set("ProductVersion", version)
        .set("FileVersion", version)
        .compile()
        .expect("Windows SDK resources");
}

//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/smooth.ico")
        .set_manifest_file("res/smooth.manifest")
        .set("ProductName", "Haneul")
        .set("FileDescription", "Haneul")
        .set("CompanyName", "Haneul, a modified version of Smooth")
        .set("OriginalFilename", "haneul.exe")
        .set("InternalName", "haneul")
        .set("LegalCopyright", "Smooth contributors; modified for Haneul since 2026-12-29, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}

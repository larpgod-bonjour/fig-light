// Embed the app icon and version details shown by Explorer and Task Manager.
fn main() {
    println!("cargo:rerun-if-changed=assets/fblite.ico");
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/fblite.ico")
        .set("ProductName", "FIG Light")
        .set("FileDescription", "FIG Light")
        .set("OriginalFilename", "FIG Light.exe");
    res.compile().expect("embed Windows resources");
}

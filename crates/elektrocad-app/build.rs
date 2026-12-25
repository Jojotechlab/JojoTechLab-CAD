//! Packt unter Windows das Programm-Symbol und den Namen in die .exe-Datei.

fn main() {
    println!("cargo:rerun-if-changed=icon/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let ergebnis = winresource::WindowsResource::new()
        .set_icon("icon/icon.ico")
        .set("ProductName", "JojoTechLab CAD")
        .set("FileDescription", "JojoTechLab CAD") // dieser Name steht im Task-Manager
        .compile();
    // Fehlt das Windows-SDK, läuft das Programm trotzdem, nur ohne Symbol
    if let Err(fehler) = ergebnis {
        println!("cargo:warning=Programm-Symbol fehlt in der .exe-Datei: {fehler}");
    }
}

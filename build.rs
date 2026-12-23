fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        resource();
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") { static_cpp() }
    }
}

/// Windows does not ship libstdc++, and fdk-aac-sys asks for the shared one. A search folder that
/// holds only the static archive makes the linker put it inside the program.
fn static_cpp() {
    let out = std::process::Command::new("x86_64-w64-mingw32-gcc").arg("-print-file-name=libstdc++.a").output().expect("run x86_64-w64-mingw32-gcc");
    let lib = String::from_utf8(out.stdout).expect("compiler path");
    let dir = std::env::var("OUT_DIR").unwrap();
    std::fs::copy(lib.trim(), format!("{dir}/libstdc++.a")).expect("copy libstdc++.a");
    println!("cargo:rustc-link-search=native={dir}");
}

fn resource() {
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/icon.ico").set("ProductName", "MusicMaker").set("FileDescription", "MusicMaker");
    r.set_manifest(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings><dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness><longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware></windowsSettings></application>
  <dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="amd64" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
</assembly>"#);
    r.compile().expect("compile Windows resources");
}

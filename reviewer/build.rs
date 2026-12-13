fn main() {
    tauri_build::build();
    // LLVM windres on macOS ignores the UTF-8 pragma in Tauri's resource.rc.
    if cfg!(target_os = "macos") && std::env::var("TARGET").as_deref() == Ok("x86_64-pc-windows-gnullvm") {
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let compiled = std::process::Command::new("x86_64-w64-mingw32-windres")
            .args(["--codepage=65001", "--output-format=coff", "-i"])
            .arg(out.join("resource.rc")).arg("-o").arg(out.join("resource.lib"))
            .status().expect("Windows 资源编译器不可用");
        assert!(compiled.success(), "Windows 图标和中文名称编译失败");
    }
}

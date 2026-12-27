fn main() {
    println!("cargo:rerun-if-changed=assets/icons/oxide.ico");
    println!("cargo:rerun-if-changed=assets/icons/oxide.png");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let ico_path = std::env::current_dir()
            .unwrap()
            .join("assets")
            .join("icons")
            .join("oxide.ico");
        let ico_escaped = ico_path.to_string_lossy().replace('\\', "/");

        let rc_path = out_dir.join("oxide_icon.rc");
        std::fs::write(&rc_path, format!("1 ICON \"{}\"\n", ico_escaped)).unwrap();

        let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
        if env == "msvc" {
            let res_path = out_dir.join("oxide_icon.res");
            let status = std::process::Command::new("rc.exe")
                .args([
                    "/nologo",
                    "/fo",
                    &res_path.to_string_lossy(),
                    &rc_path.to_string_lossy(),
                ])
                .status();
            if status.is_ok_and(|s| s.success()) {
                println!(
                    "cargo:rustc-link-arg-bin=oxide-launcher={}",
                    res_path.display()
                );
            }
        } else {
            let obj_path = out_dir.join("oxide_icon.o");
            let status = std::process::Command::new("windres")
                .args([
                    &rc_path.to_string_lossy(),
                    "-O",
                    "coff",
                    "-o",
                    &obj_path.to_string_lossy(),
                ])
                .status();
            if status.is_ok_and(|s| s.success()) {
                println!(
                    "cargo:rustc-link-arg-bin=oxide-launcher={}",
                    obj_path.display()
                );
            }
        }
    }
}

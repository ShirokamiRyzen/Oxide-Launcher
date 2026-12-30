fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/oxide.ico");
    println!("cargo:rerun-if-changed=../../assets/icons/oxide.png");

    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icons/oxide.ico");
        res.compile().expect("Failed to compile Windows icon resource");
    }
}

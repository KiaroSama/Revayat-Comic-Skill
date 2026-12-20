#![forbid(unsafe_code)]

fn main() {
    println!("cargo::rerun-if-changed=logo.rc");
    println!("cargo::rerun-if-changed=../../docs/brand/Logo.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let target = std::env::var("TARGET").unwrap();
        let resource =
            std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("logo.res");
        let status = find_msvc_tools::find(&target, "rc.exe")
            .expect("Windows SDK resource compiler required")
            .args(["/nologo", "/fo"])
            .arg(&resource)
            .arg("logo.rc")
            .status()
            .expect("run Windows SDK resource compiler");
        assert!(status.success(), "could not compile the Revayat icon");
        println!(
            "cargo::rustc-link-arg-bin=revayat-comic={}",
            resource.display()
        );
    }
}

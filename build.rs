fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/aero.rc");

    #[cfg(target_os = "windows")]
    {
        use std::env;
        use std::path::PathBuf;
        use std::process::Command;

        if std::path::Path::new("assets/icon.ico").exists()
            && std::path::Path::new("assets/aero.rc").exists()
        {
            let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
            let res_path = out_dir.join("aero.res");

            let status = Command::new("rc.exe")
                .args(["/fo", res_path.to_str().unwrap(), "assets/aero.rc"])
                .status();

            if let Ok(st) = status {
                if st.success() {
                    println!("cargo:rustc-link-arg-bins={}", res_path.display());
                }
            }
        }
    }
}

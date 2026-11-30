use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_src = manifest_dir.join("icons").join("icon.ico");
    if !ico_src.exists() {
        return;
    }

    // Copy icon into OUT_DIR (which has no spaces) so MinGW windres never fails on paths with spaces
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let ico_dst = out_dir.join("icon.ico");
    let rc_path = out_dir.join("liquidytm.rc");
    let res_obj = out_dir.join("liquidytm_res.o");

    let _ = fs::copy(&ico_src, &ico_dst);
    let rc_content = r#"1 ICON "icon.ico"
1 VERSIONINFO
FILEVERSION 0,2,0,0
PRODUCTVERSION 0,2,0,0
FILEFLAGSMASK 0x3fL
FILEOS 0x40004L
FILETYPE 0x1L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "anesbo"
            VALUE "FileDescription", "LiquidYTM - Pure-Rust Audiophile YouTube Music Client"
            VALUE "FileVersion", "0.2.0"
            VALUE "InternalName", "LiquidYTM"
            VALUE "OriginalFilename", "LiquidYTM.exe"
            VALUE "ProductName", "LiquidYTM"
            VALUE "ProductVersion", "0.2.0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#;
    if fs::write(&rc_path, rc_content).is_err() {
        return;
    }

    let windres_candidates = [
        "windres",
        "x86_64-w64-mingw32-windres",
        r"C:\Users\anes\winlibs\mingw64\bin\windres.exe",
        r"C:\msys64\mingw64\bin\windres.exe",
    ];

    for tool in windres_candidates {
        let status = Command::new(tool)
            .current_dir(&out_dir)
            .args([
                "-i",
                "liquidytm.rc",
                "-o",
                "liquidytm_res.o",
                "-O",
                "coff",
            ])
            .status();
        if let Ok(s) = status {
            if s.success() && res_obj.exists() {
                println!("cargo:rustc-link-arg={}", res_obj.display());
                return;
            }
        }
    }
}

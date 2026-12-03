//! Incrusta el icono `assets/kuki.ico` como recurso del `.exe` de Windows (Explorador, escritorio, accesos
//! directos). Usa `windres` de mingw directamente para no agregar dependencias.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/kuki.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc = out.join("kuki.rc");
    let ico = manifest.join("assets").join("kuki.ico");
    std::fs::write(&rc, format!("1 ICON \"{}\"\n", ico.display())).unwrap();
    let object = out.join("kuki-icon.o");
    let windres = env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    let status = Command::new(&windres)
        .arg(&rc)
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&object)
        .status()
        .unwrap_or_else(|e| panic!("no se pudo ejecutar {windres}: {e}"));
    assert!(status.success(), "{windres} falló");
    println!("cargo:rustc-link-arg-bins={}", object.display());
}

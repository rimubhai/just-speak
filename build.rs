//! Puts the icons into the Windows program.

use std::{env, path::Path, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=installer/windows/just-speak.rc");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = env::var("OUT_DIR").unwrap();
    let object = Path::new(&out).join("just-speak-resources.o");
    let made = ["x86_64-w64-mingw32-windres", "windres"]
        .iter()
        .any(|tool| {
            Command::new(tool)
                .args(["installer/windows/just-speak.rc", "-O", "coff", "-o"])
                .arg(&object)
                .status()
                .is_ok_and(|done| done.success())
        });
    if made {
        println!("cargo:rustc-link-arg-bins={}", object.display());
    } else {
        println!("cargo:warning=windres not found; Windows exe built without embedded icon resource");
    }
}

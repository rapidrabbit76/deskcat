use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=src/mac_events.m");
    let object = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("mac_events.o");
    assert!(
        Command::new("xcrun")
            .args([
                "clang",
                "-fobjc-arc",
                "-fblocks",
                "-O2",
                "-mmacosx-version-min=12.0",
                "-c",
                "src/mac_events.m",
                "-o"
            ])
            .arg(&object)
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-arg={}", object.display());
    for framework in [
        "Foundation",
        "CoreAudio",
        "CoreGraphics",
        "AppKit",
        "CoreBluetooth",
        "ServiceManagement",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}

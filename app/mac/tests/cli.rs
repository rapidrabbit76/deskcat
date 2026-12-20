use std::process::Command;

#[test]
fn usb_uses_the_same_command_language() {
    let out = Command::new(env!("CARGO_BIN_EXE_deskcat"))
        .args(["--dry-run", "--usb", "light", "25"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(out.stdout, b"light 25\n");
}

#[test]
fn dry_run_shows_exact_gatt_value_without_a_radio() {
    let out = Command::new(env!("CARGO_BIN_EXE_deskcat"))
        .args(["--dry-run", "look", "-100", "50"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(out.stdout, b"look -100 50\n");
}

#[test]
fn malformed_gaze_fails_before_scanning() {
    let out = Command::new(env!("CARGO_BIN_EXE_deskcat"))
        .args(["look", "100", "101"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("-100"));
}

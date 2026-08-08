use std::process::Command;

fn x3dctl() -> Command {
    Command::new(env!("CARGO_BIN_EXE_x3dctl"))
}

#[test]
fn explain_has_a_versioned_json_contract() {
    let output = x3dctl()
        .args(["explain", "--json"])
        .output()
        .expect("run x3dctl");

    assert!(output.status.success());
    let response: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("JSON response");
    assert_eq!(response["schema_version"], 1);
    assert_eq!(response["command"], "explain");
    assert!(response["does_not_change"].is_array());
}

#[test]
fn config_print_is_read_only_and_machine_readable() {
    let output = x3dctl()
        .args(["config", "print", "cache", "--json"])
        .output()
        .expect("run x3dctl");

    assert!(output.status.success());
    let response: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("JSON response");
    assert_eq!(response["command"], "config print");
    assert_eq!(
        response["module_option"],
        "options amd_3d_vcache x3d_mode=cache"
    );
}

#[test]
fn completions_and_version_are_available() {
    let version = x3dctl().arg("--version").output().expect("run x3dctl");
    assert!(version.status.success());
    assert!(String::from_utf8_lossy(&version.stdout).starts_with("x3dctl 0.1.0"));

    let completions = x3dctl()
        .args(["completions", "bash"])
        .output()
        .expect("run x3dctl");
    assert!(completions.status.success());
    assert!(String::from_utf8_lossy(&completions.stdout).contains("_x3dctl"));
}

#[test]
fn watch_rejects_an_invalid_interval_before_touching_hardware() {
    let output = x3dctl()
        .args(["watch", "--interval", "0"])
        .output()
        .expect("run x3dctl");

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("interval must be a positive number"));
}

#[test]
fn watch_rejects_an_unrepresentable_interval_before_touching_hardware() {
    let output = x3dctl()
        .args(["watch", "--interval", "1e100"])
        .output()
        .expect("run x3dctl");

    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("interval is too large to represent as a duration")
    );
}

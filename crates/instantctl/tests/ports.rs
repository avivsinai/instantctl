use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct TestHome(PathBuf);
impl TestHome {
    fn new() -> Self {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/ports-test-homes")
            .join(format!(
                "{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for TestHome {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn cli(args: &[&str]) -> Output {
    cli_with_token("", args)
}
fn cli_with_token(token: &str, args: &[&str]) -> Output {
    let home = TestHome::new();
    Command::new(env!("CARGO_BIN_EXE_instantctl"))
        .env("HOME", &home.0)
        .env("XDG_CACHE_HOME", home.0.join("cache"))
        .env("XDG_CONFIG_HOME", home.0.join("config"))
        .env("HPE_INSTANT_ON_TOKEN", token)
        .args(args)
        .output()
        .unwrap()
}
fn error(output: Output) -> Value {
    assert!(output.stdout.is_empty());
    assert_eq!(output.status.code(), Some(2));
    serde_json::from_slice(&output.stderr).unwrap()
}
#[test]
fn all_port_verbs_parse_and_stop_at_empty_credentials() {
    for args in [
        vec!["port", "set", "Switch", "1", "--enabled", "false"],
        vec!["port", "set", "Switch", "1,2", "--enabled", "false"],
        vec!["port", "power-cycle", "Switch", "1", "--apply", "--yes"],
        vec!["port", "find", "Garage Pi"],
        vec!["port", "cable-test", "Switch", "1", "--apply", "--yes"],
        vec![
            "port",
            "connectivity-test",
            "Switch",
            "1.1.1.1",
            "--apply",
            "--yes",
        ],
        vec![
            "port",
            "mirror",
            "Switch",
            "--enabled",
            "--destination",
            "2",
            "--sources",
            "1",
        ],
        vec!["port", "profile", "list"],
        vec!["port", "profile", "show", "Default"],
        vec!["port", "profile", "create", "test", "--from", "Default"],
        vec!["port", "profile", "set", "test", "--storm-control", "true"],
        vec!["port", "profile", "remove", "test", "--apply", "--yes"],
        vec!["port", "poe-schedule", "show"],
        vec![
            "port",
            "poe-schedule",
            "set",
            "--active",
            "simple",
            "--days",
            "mon,tue",
            "--all-day",
        ],
        vec!["port", "eee", "show"],
        vec!["port", "eee", "set", "true"],
        vec![
            "lag", "create", "Switch", "1", "--ports", "1,2", "--mode", "lacp",
        ],
        vec![
            "lag", "remove", "Switch", "1", "--force", "--apply", "--yes",
        ],
    ] {
        let e = error(cli(&args));
        assert_eq!(e["kind"], "config", "{args:?}: {e}");
        assert!(e["message"].as_str().unwrap().contains("TOKEN"));
    }
}
#[test]
fn noninteractive_apply_refuses_before_credentials_for_every_write() {
    for mut args in [
        vec!["port", "set", "Switch", "1", "--enabled", "false"],
        vec!["port", "power-cycle", "Switch", "1"],
        vec!["port", "cable-test", "Switch", "1"],
        vec!["port", "connectivity-test", "Switch", "1.1.1.1"],
        vec!["port", "mirror", "Switch"],
        vec!["port", "profile", "create", "test", "--from", "Default"],
        vec!["port", "profile", "set", "test", "--name", "New"],
        vec!["port", "profile", "remove", "test"],
        vec!["port", "poe-schedule", "set", "--active", "none"],
        vec!["port", "eee", "set", "true"],
        vec!["lag", "create", "Switch", "1", "--ports", "1,2"],
        vec!["lag", "remove", "Switch", "1"],
    ] {
        args.push("--apply");
        let e = error(cli(&args));
        assert_eq!(e["kind"], "confirmation_required", "{args:?}: {e}");
        assert!(!e["message"].as_str().unwrap().contains("TOKEN"));
    }
}
#[test]
fn static_token_port_write_warns_once_that_saved_protection_is_not_applied() {
    // Without --site these commands stop before any request.
    for (args, warnings) in [
        (vec!["port", "power-cycle", "Switch", "1"], 1),
        (vec!["lag", "remove", "Switch", "1"], 1),
        (vec!["port", "find", "Garage Pi"], 0),
    ] {
        let output = cli_with_token("ports-test-static-token", &args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(
            stderr
                .matches("saved protected ports are not applied")
                .count(),
            warnings,
            "{args:?}: {stderr}"
        );
    }
}
#[test]
fn cycle_has_no_force_override_and_invalid_ports_are_usage() {
    for args in [
        vec!["port", "power-cycle", "Switch", "14", "--force"],
        vec!["port", "power-cycle", "Switch", "0"],
        vec!["port", "set", "Switch", "1"],
        vec!["port", "set", "Switch", "1,0", "--enabled", "false"],
        vec!["port", "set", "Switch", "1", "2", "--enabled", "false"],
        vec!["port", "set", "Switch", "1", "--poe-mode", "disabled"],
        vec!["lag", "create", "Switch", "0", "--ports", "1,2"],
    ] {
        assert_eq!(error(cli(&args))["kind"], "usage", "{args:?}");
    }
}
#[test]
fn credential_profile_is_not_a_port_setting() {
    let args = ["--profile", "work", "port", "set", "Switch", "1"];
    let e = error(cli(&args));
    assert_eq!(e["kind"], "usage", "{args:?}: {e}");
    assert!(e["message"].as_str().unwrap().contains("--port-profile"));

    let args = [&args[..], &["--port-profile", "Cameras"]].concat();
    let e = error(cli(&args));
    assert_eq!(e["kind"], "config", "{args:?}: {e}");
}
#[test]
fn mirror_direction_without_enabled_is_refused_before_credentials() {
    let e = error(cli(&["port", "mirror", "Switch", "--direction", "rx"]));
    assert_eq!(e["kind"], "usage", "{e}");
    assert!(e["message"].as_str().unwrap().contains("--enabled"));
}
#[test]
fn port_help_exposes_feature_commands() {
    let output = cli(&["port", "--help"]);
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    for verb in [
        "power-cycle",
        "find",
        "set",
        "profile",
        "poe-schedule",
        "eee",
        "mirror",
        "cable-test",
        "connectivity-test",
    ] {
        assert!(help.contains(verb), "{verb}");
    }
}

#[test]
fn mirror_option_set_conflicts_are_refused_before_credentials() {
    for args in [
        vec![
            "port",
            "mirror",
            "Switch",
            "--enabled",
            "--destination",
            "2",
        ],
        vec![
            "port",
            "mirror",
            "Switch",
            "--enabled",
            "--sources",
            "1",
            "--network",
            "LAN",
        ],
        vec![
            "port",
            "mirror",
            "Switch",
            "--destination",
            "2",
            "--sources",
            "1",
        ],
        vec!["port", "mirror", "Switch", "--network", "LAN"],
    ] {
        let e = error(cli(&args));
        assert_eq!(e["kind"], "usage", "{args:?}: {e}");
        assert!(
            !e["message"]
                .as_str()
                .unwrap()
                .contains("HPE_INSTANT_ON_TOKEN"),
            "{args:?}: {e}"
        );
    }
}

#[test]
fn lag_create_port_count_is_refused_before_credentials() {
    for args in [
        vec!["lag", "create", "Switch", "1", "--ports", "1"],
        vec!["lag", "create", "Switch", "1", "--ports", "1,1"],
    ] {
        let e = error(cli(&args));
        assert_eq!(e["kind"], "usage", "{args:?}: {e}");
        assert!(
            e["message"]
                .as_str()
                .unwrap()
                .contains("at least two different ports"),
            "{args:?}: {e}"
        );
    }
}

#![cfg(unix)]
use std::{fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn deployment_requires_explicit_target_and_propagates_failure() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("Note/Research")).unwrap();
    fs::create_dir_all(root.join("Note/Tech")).unwrap();
    fs::write(root.join("Note/Tech/test.md"), "---\nblog: true\nblog_title: Test\nblog_date: '2026-10-18'\nblog_url: https://notes.example.net/articles/posts/test/\n---\nBody\n").unwrap();
    let npx = root.join("npx");
    fs::write(
        &npx,
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$LOG\"\nexit 42\n",
    )
    .unwrap();
    fs::set_permissions(npx, fs::Permissions::from_mode(0o755)).unwrap();
    let log = root.join("args");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_inkvyr"));
    cmd.current_dir(root)
        .env("INKVYR_URL", "https://notes.example.net/")
        .env("PATH", root)
        .env("LOG", &log)
        .env_remove("INKVYR_PROJECT")
        .env_remove("INKVYR_VAULT");
    cmd.arg("deploy");
    assert!(!cmd.output().unwrap().status.success());
    assert!(!log.exists());
    cmd.env("INKVYR_PROJECT", "example-only");
    assert!(!cmd.output().unwrap().status.success());
    let args = fs::read_to_string(log).unwrap();
    assert!(args.contains("example-only"));
    assert!(args.contains("pages\ndeploy\n"));
    assert!(args.contains("--project-name=example-only"));
}

use std::process::{Command, Output};

fn inkvyr(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_inkvyr"));
    command
        .args(args)
        .env_remove("INKVYR_VAULT")
        .env_remove("INKVYR_PROJECT");
    command
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn prints_the_version() {
    for flag in ["--version", "-V"] {
        let output = inkvyr(&[flag]).output().unwrap();
        assert!(output.status.success());
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            format!("inkvyr {}", env!("CARGO_PKG_VERSION"))
        );
    }
}

#[test]
fn help_names_the_binary_and_has_no_preview() {
    let output = inkvyr(&["--help"]).output().unwrap();
    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(help.contains("inkvyr <build|deploy>"));
    assert!(!help.contains("preview"));
    assert!(!inkvyr(&["preview"]).output().unwrap().status.success());
}

#[test]
fn deploy_requires_an_explicit_project_before_building() {
    let tmp = tempfile::tempdir().unwrap();
    let vault = tmp.path().to_str().unwrap();
    let output = inkvyr(&["deploy", "--vault", vault]).output().unwrap();
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("INKVYR_PROJECT"),
        "{}",
        stderr(&output)
    );
    // Nothing was built: the vault check would otherwise report the missing Note/.
    assert!(!stderr(&output).contains("Missing Note/"));
}

#[test]
fn vault_comes_from_env_then_current_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let from_env = inkvyr(&["build"])
        .env("INKVYR_VAULT", tmp.path())
        .output()
        .unwrap();
    assert!(!from_env.status.success());
    assert!(
        stderr(&from_env).contains("Missing Note/"),
        "{}",
        stderr(&from_env)
    );

    let from_cwd = inkvyr(&["build"]).current_dir(tmp.path()).output().unwrap();
    assert!(!from_cwd.status.success());
    assert!(
        stderr(&from_cwd).contains("Missing Note/"),
        "{}",
        stderr(&from_cwd)
    );
}

#![cfg(not(feature = "ci-autoclean"))]

#[path = "../src/test_helpers.rs"]
mod test_helpers;

use crate::test_helpers::bin_path;
use pretty_assertions::assert_eq;
use std::process::Command;

fn assert_help(args: &[&str], expected: &[&str]) {
    let output = Command::new(bin_path()).args(args).output().unwrap();
    assert!(output.status.success(), "help failed: {output:?}");
    let help = String::from_utf8(output.stdout).unwrap();
    for item in expected {
        assert!(help.contains(item), "missing {item:?} in help:\n{help}");
    }
}

#[test]
fn run_help() {
    assert_help(
        &["--help"],
        &[
            "Manage cargo cache",
            "Usage: cargo [OPTIONS] [COMMAND]",
            "--list-dirs",
            "--remove-dir",
            "--gc",
            "--fsck",
            "--info",
            "--keep-duplicate-crates",
            "--dry-run",
            "--autoclean",
            "--autoclean-expensive",
            "--top-cache-items",
            "--remove-if-younger-than",
            "--remove-if-older-than",
            "query",
            "local",
            "registry",
            "sccache",
            "clean-unref",
            "toolchain",
            "trim",
            "verify",
        ],
    );
}

#[test]
fn run_help_subcommand() {
    assert_help(
        &["cache", "--help"],
        &[
            "Manage cargo cache",
            "Usage: cargo cache [OPTIONS] [COMMAND]",
            "--list-dirs",
            "--remove-dir",
            "--autoclean",
            "query",
            "trim",
            "verify",
        ],
    );
}

#[test]
fn run_help_query() {
    assert_help(
        &["cache", "query", "--help"],
        &[
            "run a query",
            "Usage: cargo cache query [OPTIONS] [QUERY]",
            "--sort-by",
            "size",
            "name",
            "--human-readable",
        ],
    );
}

#[test]
fn all_versions_are_equal() {
    let mut versions = Vec::new();
    for args in [&["-V"][..], &["cache", "-V"], &["--version"], &["version"]] {
        let output = Command::new(bin_path()).args(args).output().unwrap();
        assert!(output.status.success(), "version failed: {output:?}");
        versions.push(String::from_utf8(output.stdout).unwrap());
    }
    assert!(versions[0].starts_with(concat!("cargo-cache ", env!("CARGO_PKG_VERSION"))));
    for version in &versions[1..] {
        assert_eq!(&versions[0], version);
    }
}

#[test]
fn bare_dry_run_warns() {
    let cc_dryrun = Command::new(bin_path())
        .arg("cache")
        .arg("--dry-run")
        .output();
    assert!(
        cc_dryrun.is_ok(),
        "cargo-cache --dry-run failed: '{cc_dryrun:?}'"
    );

    let stderr = String::from_utf8_lossy(&cc_dryrun.unwrap().stderr).into_owned();
    let last_line = stderr.lines().last();
    // last line must be this warning:
    assert_eq!(last_line, Some("Warning: there is nothing to be dry run!"));
}

#[test]
fn query_subcmd_long() {
    let query_cmd = Command::new(bin_path()).arg("query").output();
    assert!(
        query_cmd.is_ok(),
        "cargo-cache query failed: '{query_cmd:?}'"
    );
}

#[test]
fn query_subcmd_short() {
    let query_cmd = Command::new(bin_path()).arg("q").output();
    assert!(
        query_cmd.is_ok(),
        "cargo-cache query failed: '{query_cmd:?}'"
    );
}

#[test]
fn query_subcmd_hyphen_long() {
    let query_cmd = Command::new(bin_path()).arg("cache-query").output();
    assert!(
        query_cmd.is_ok(),
        "cargo-cache query failed: '{query_cmd:?}'"
    );
}

#[test]
fn query_subcmd_hyphen_short() {
    let query_cmd = Command::new(bin_path()).arg("cache-q").output();
    assert!(
        query_cmd.is_ok(),
        "cargo-cache query failed: '{query_cmd:?}'"
    );
}

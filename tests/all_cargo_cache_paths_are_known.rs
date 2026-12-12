// Copyright 2019-2020 Matthias Krüger. See the COPYRIGHT
// file at the top-level directory of this distribution.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

use std::path::Path;
use std::process::Command;
use walkdir::WalkDir;

fn is_known_path(path: &Path) -> bool {
    let parts: Vec<_> = path.iter().map(|part| part.to_str().unwrap()).collect();
    match parts.as_slice() {
        [] => true,
        [
            ".crates.toml"
            | ".crates2.json"
            | ".global-cache"
            | ".package-cache"
            | ".package-cache-mutate"
            | "bin"
            | "git"
            | "registry",
        ] => true,
        ["bin", name] => *name == format!("testcrate{}", std::env::consts::EXE_SUFFIX),
        ["git", "CACHEDIR.TAG" | "checkouts" | "db"] => true,
        ["git", "checkouts" | "db", name] => name
            .strip_prefix("clippy_travis_test-")
            .is_some_and(|suffix| !suffix.is_empty()),
        ["registry", "CACHEDIR.TAG" | "cache" | "index" | "src"] => true,
        ["registry", "cache" | "index" | "src", name] => name
            .strip_prefix("index.crates.io-")
            .is_some_and(|suffix| !suffix.is_empty()),
        _ => false,
    }
}

#[test]
fn recognizes_cargo_metadata_files_without_accepting_unknown_paths() {
    for path in [".global-cache", ".package-cache", ".package-cache-mutate"] {
        assert!(is_known_path(Path::new(path)), "{path}");
    }
    for path in [
        ".package-cache-extra",
        "registry/unknown",
        "git/db/unexpected",
    ] {
        assert!(!is_known_path(Path::new(path)), "{path}");
    }
}

#[allow(non_snake_case)]
#[test]
#[cfg_attr(feature = "offline_tests", ignore)]
fn CARGO_HOME_subdirs_are_known() {
    let cargo_v = Command::new("cargo").arg("--version").output().unwrap();
    let version_output = String::from_utf8_lossy(&cargo_v.stdout);

    // https://github.com/rust-lang/cargo/pull/10553
    let disallowed_versions = ["1.57", "1.60", "1.61", "1.62", "1.68", "1.69"];
    if disallowed_versions
        .iter()
        .any(|version| version_output.contains(version))
    {
        return;
    }

    let temp_dir = tempfile::tempdir().unwrap();
    let cargo_home = temp_dir.path().join("cargo-home");
    let fixture = Path::new("tests/all_cargo_home_paths_are_known/testcrate");
    let project = temp_dir.path().join("testcrate");
    std::fs::create_dir_all(project.join("src")).unwrap();
    for path in ["Cargo.toml", "Cargo.lock", "src/main.rs"] {
        std::fs::copy(fixture.join(path), project.join(path)).unwrap();
    }
    let output = Command::new("cargo")
        .args(["install", "--path"])
        .arg(project)
        .arg("--debug")
        .env("CARGO_TARGET_DIR", temp_dir.path().join("target"))
        .env("CARGO_HOME", &cargo_home)
        .output()
        .expect("failed to run cargo install");
    assert!(
        output.status.success(),
        "cargo install failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    for path in [
        ".crates.toml",
        ".crates2.json",
        ".package-cache",
        "bin",
        "git/checkouts",
        "git/db",
        "registry/cache",
        "registry/index",
        "registry/src",
    ] {
        assert!(cargo_home.join(path).exists(), "missing Cargo path: {path}");
    }
    assert!(
        cargo_home
            .join("bin")
            .join(format!("testcrate{}", std::env::consts::EXE_SUFFIX))
            .is_file(),
        "installed testcrate executable not found"
    );
    for (directory, prefix) in [
        ("git/checkouts", "clippy_travis_test-"),
        ("git/db", "clippy_travis_test-"),
        ("registry/cache", "index.crates.io-"),
        ("registry/index", "index.crates.io-"),
        ("registry/src", "index.crates.io-"),
    ] {
        let entries = std::fs::read_dir(cargo_home.join(directory)).unwrap();
        assert!(
            entries.map(|entry| entry.unwrap().file_name()).any(|name| {
                name.to_str()
                    .and_then(|name| name.strip_prefix(prefix))
                    .is_some_and(|suffix| !suffix.is_empty())
            }),
            "missing expected entry in {directory}"
        );
    }

    for entry in WalkDir::new(&cargo_home).max_depth(3) {
        let entry = entry.unwrap();
        let relative = entry.path().strip_prefix(&cargo_home).unwrap();
        assert!(is_known_path(relative), "unknown Cargo path: {relative:?}");
    }
}

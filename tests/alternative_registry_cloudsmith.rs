// Copyright 2019-2020 Matthias Krüger. See the COPYRIGHT
// file at the top-level directory of this distribution.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

#[path = "../src/test_helpers.rs"]
mod test_helpers;

use crate::test_helpers::bin_path;
use regex::Regex;
use std::process::Command;

fn assert_output_matches(output: &str, pattern: &str) {
    let regex = Regex::new(pattern).unwrap();
    assert!(regex.is_match(output), "missing {pattern:?} in:\n{output}");
}

#[test]
#[cfg_attr(feature = "offline_tests", ignore)]
fn alternative_registry_works() {
    let temp_dir = tempfile::tempdir().unwrap();
    let cargo_home = temp_dir.path().join("cargo-home");
    std::fs::create_dir(&cargo_home).unwrap();
    std::fs::write(
        cargo_home.join("config.toml"),
        r#"[registries]
cloudsmith = { index = "https://dl.cloudsmith.io/public/matthias-kruger/ccart/cargo/index.git" }
[net]
git-fetch-with-cli = true
"#,
    )
    .expect("failed to write Cargo configuration");

    let fixture = std::path::Path::new("tests/cloudsmith_registry_test/use_cloudsmith_dep");
    let project = temp_dir.path().join("testcrate");
    std::fs::create_dir_all(project.join("src")).unwrap();
    for path in ["Cargo.toml", "Cargo.lock", "src/main.rs"] {
        std::fs::copy(fixture.join(path), project.join(path)).unwrap();
    }

    let fetch = Command::new("cargo")
        .arg("fetch")
        .current_dir(project)
        .env("CARGO_HOME", &cargo_home)
        .output()
        .expect("failed to run cargo fetch");
    assert!(
        fetch.status.success(),
        "cargo fetch failed:\n{}",
        String::from_utf8_lossy(&fetch.stderr)
    );

    let summary = Command::new(bin_path())
        .env("CARGO_HOME", &cargo_home)
        .output()
        .expect("failed to run cargo-cache");
    assert!(
        summary.status.success(),
        "cargo-cache failed:\n{}",
        String::from_utf8_lossy(&summary.stderr)
    );
    let summary = String::from_utf8(summary.stdout).unwrap();
    for pattern in [
        r"(?m)^\s+2 registry indices:\s+\S",
        r"(?m)^\s+2 crate archives:\s+\S",
        r"(?m)^\s+2 crate source checkouts:\s+\S",
    ] {
        assert_output_matches(&summary, pattern);
    }

    let registries = Command::new(bin_path())
        .arg("registry")
        .env("CARGO_HOME", &cargo_home)
        .output()
        .expect("failed to run cargo-cache registry");
    assert!(
        registries.status.success(),
        "cargo-cache registry failed:\n{}",
        String::from_utf8_lossy(&registries.stderr)
    );
    let registries = String::from_utf8(registries.stdout).unwrap();
    let sections: Vec<_> = registries.split("  Registry: ").skip(1).collect();
    assert_eq!(
        sections.len(),
        2,
        "unexpected registry output:\n{registries}"
    );
    for registry in ["dl.cloudsmith.io", "index.crates.io"] {
        let section = sections
            .iter()
            .find(|section| section.lines().next().unwrap().starts_with(registry))
            .unwrap_or_else(|| panic!("missing registry {registry}:\n{registries}"));
        for pattern in [
            r"(?m)^\s+Registry index:\s+\S",
            r"(?m)^\s+1 crate archives:\s+\S",
            r"(?m)^\s+1 crate source checkouts:\s+\S",
        ] {
            assert_output_matches(section, pattern);
        }
    }
}

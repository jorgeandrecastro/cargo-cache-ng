// Copyright 2017-2020 Matthias Krüger. See the COPYRIGHT
// file at the top-level directory of this distribution.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

#[path = "common/size_fixture.rs"]
mod size_fixture;
#[path = "../src/test_helpers.rs"]
mod test_helpers;

use crate::test_helpers::bin_path;
use size_fixture::{assert_summary_line, entries, file_size};
use std::process::Command;

#[test]
#[cfg_attr(feature = "offline_tests", ignore)]
fn build_and_check_size_test() {
    let (_temp_dir, cargo_home, expected_sources) = size_fixture::setup();
    let expected_archives: Vec<_> = expected_sources
        .iter()
        .map(|name| format!("{name}.crate"))
        .collect();

    let archives = cargo_home.join("registry/cache");
    let sources = cargo_home.join("registry/src");
    assert_eq!(entries(&archives), expected_archives);
    assert_eq!(entries(&sources), expected_sources);

    let output = Command::new(bin_path())
        .env("CARGO_HOME", &cargo_home)
        .output()
        .expect("failed to run cargo-cache");
    assert!(
        output.status.success(),
        "cargo-cache failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = String::from_utf8(output.stdout).unwrap();
    let count = expected_sources.len();
    assert_summary_line(
        &output,
        &format!("{count} crate archives:"),
        file_size(&archives),
    );
    assert_summary_line(
        &output,
        &format!("{count} crate source checkouts:"),
        file_size(&sources),
    );
}

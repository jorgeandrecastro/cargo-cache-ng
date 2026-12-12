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

use size_fixture::{assert_summary_line, entries, file_size};
use std::process::Command;
use test_helpers::bin_path;

#[test]
#[cfg_attr(feature = "offline_tests", ignore)]
fn spurious_files_in_cache_test() {
    let (_temp_dir, cargo_home, expected_sources) = size_fixture::setup();
    let registry = cargo_home.join("registry");
    let archives = registry.join("cache");
    let mut registry_dirs = std::fs::read_dir(&archives).unwrap();
    let registry_name = registry_dirs.next().unwrap().unwrap().file_name();
    assert!(registry_dirs.next().is_none(), "expected one registry");

    let archive_registry = archives.join(&registry_name);
    let source_registry = registry.join("src").join(&registry_name);
    let index_registry = registry.join("index").join(&registry_name);
    assert!(source_registry.is_dir() && index_registry.is_dir());

    for path in [
        "file1.txt",
        "file2",
        "registry/file3.ogg",
        "registry/cache/file4",
        "registry/index/file5",
        "registry/src/file6",
    ] {
        std::fs::write(cargo_home.join(path), b"ignored").unwrap();
    }
    std::fs::write(archive_registry.join("file7"), b"archive extra").unwrap();
    std::fs::write(index_registry.join("file8"), b"index extra").unwrap();
    std::fs::write(source_registry.join("file9"), b"source extra").unwrap();
    std::fs::create_dir(archive_registry.join("foo_dir")).unwrap();

    for dir in ["git", "git/checkouts", "git/db"] {
        std::fs::create_dir_all(cargo_home.join(dir)).unwrap();
        for file in [".DS_STORE", "unexpected"] {
            std::fs::write(cargo_home.join(dir).join(file), b"ignored").unwrap();
        }
    }

    let mut expected_archives: Vec<_> = expected_sources
        .iter()
        .map(|name| format!("{name}.crate"))
        .collect();
    expected_archives.extend(["file7".to_owned(), "foo_dir".to_owned()]);
    expected_archives.sort();
    assert_eq!(entries(&archives), expected_archives);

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
    let archive_size = file_size(&archive_registry);
    let source_size = file_size(&source_registry);
    let index_size = file_size(&index_registry);
    assert_summary_line(&output, "Total:", archive_size + source_size + index_size);
    assert_summary_line(
        &output,
        "Registry:",
        archive_size + source_size + index_size,
    );
    assert_summary_line(&output, "Registry index:", index_size);
    assert_summary_line(
        &output,
        &format!("{} crate archives:", expected_archives.len()),
        archive_size,
    );
    assert_summary_line(
        &output,
        &format!("{} crate source checkouts:", expected_sources.len()),
        source_size,
    );
    assert_summary_line(&output, "0 bare git repos:", 0);
    assert_summary_line(&output, "0 git repo checkouts:", 0);
}

// Copyright 2017-2020 Matthias Krüger. See the COPYRIGHT
// file at the top-level directory of this distribution.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

use std::fs;
use std::path::Path;

use rayon::iter::*;
use walkdir::WalkDir;

#[allow(dead_code)] // only used in tests
pub(crate) fn bin_path() -> String {
    if let Some(path) = option_env!("CARGO_BIN_EXE_cargo-cache") {
        return path.to_owned();
    }

    let test_exe = std::env::current_exe().expect("Could not locate the test executable");
    let profile_dir = test_exe
        .ancestors()
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name == "deps" || name == "build")
        })
        .and_then(Path::parent)
        .expect("Could not locate the test profile directory");
    let binary = profile_dir.join(format!("cargo-cache{}", std::env::consts::EXE_SUFFIX));
    assert!(
        binary.is_file(),
        "Cargo executable not found at {}. Run `cargo build` with the same profile first.",
        binary.display()
    );
    binary
        .into_os_string()
        .into_string()
        .expect("Binary path is not UTF-8")
}

#[allow(dead_code)] // only used in tests
pub(crate) fn assert_path_end(path: &Path, wanted_vector: &[&str]) {
    // because windows and linux represent paths differently ( /foo/bar vs C:\\foo\\bar)
    // we need to take this into account when running test on windows/linux

    // the function just splits up paths into their individual components
    // and checks these against a vector string
    let components = path.components().map(|c| c.as_os_str().to_str().unwrap());
    let components_vec: Vec<&str> = components.collect();
    let wanted_len = components_vec.len() - wanted_vector.len();

    let is: &[&str] = &components_vec[wanted_len..];

    assert_eq!(is, wanted_vector);
}

#[allow(dead_code)] // only used in tests

/// get the total size and number of files of a directory
pub(crate) fn dir_size(dir: &Path) -> u64 {
    // Note: using a hashmap to cache dirsizes does apparently not pay out performance-wise
    if !dir.is_dir() {
        return 0;
    }

    // traverse recursively and sum filesizes, parallelized by rayon
    let walkdir_start = dir.display().to_string();

    let dir_size = WalkDir::new(walkdir_start)
        .into_iter()
        .map(|e| e.unwrap().path().to_owned())
        .filter(|f| f.exists()) // avoid broken symlinks
        .collect::<Vec<_>>() // @TODO perhaps WalkDir will impl ParallelIterator one day
        .par_iter()
        .filter(|f| f.exists()) // check if the file still exists. Since collecting and processing a
        // path, some time may have passed and if we have a "cargo build" operation
        // running in the directory, a temporary file may be gone already and failing to unwrap() (#43)
        .map(|f| {
            fs::metadata(f)
                .unwrap_or_else(|_| panic!("Failed to get metadata of file '{}'", &f.display()))
                .len()
        })
        .sum();

    dir_size
}

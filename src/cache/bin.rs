// Copyright 2017-2020 Matthias Krüger. See the COPYRIGHT
// file at the top-level directory of this distribution.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

use std::fs;
use std::path::PathBuf;

use crate::cache::caches::{std_entry_file_len, Cache};

pub(crate) struct BinaryCache {
    path: PathBuf,
    number_of_files: Option<usize>,
    total_size: Option<u64>,
    files_calculated: bool,
    files: Vec<PathBuf>,
}

impl BinaryCache {
    pub(crate) fn number_of_files(&mut self) -> usize {
        if let Some(number_of_files) = self.number_of_files {
            number_of_files
        } else {
            // prime the cache; this sets number_of_files
            self.files().len()
        }
    }

    /// single pass over the bin directory: fills the file list, the file count
    /// and the total size together (one `stat()` per file, via the already
    /// known `file_type()`). a missing/unreadable directory or an entry that
    /// vanished in the meantime (concurrent `cargo install`) counts as empty
    /// instead of panicking.
    fn scan(&mut self) {
        let mut files = Vec::new();
        let mut size = 0_u64;
        if let Ok(entries) = fs::read_dir(&self.path) {
            for entry in entries.filter_map(Result::ok) {
                if let Some(len) = std_entry_file_len(&entry) {
                    size += len;
                    files.push(entry.path());
                }
            }
        }
        self.number_of_files = Some(files.len());
        self.total_size = Some(size);
        self.files = files;
        self.files_calculated = true;
    }
}

impl Cache for BinaryCache {
    fn new(path: PathBuf) -> Self {
        // init fields lazily and only compute/save values as needed
        Self {
            path,
            number_of_files: None,
            total_size: None,
            files_calculated: false,
            files: Vec::new(),
        }
    }
    fn invalidate(&mut self) {
        self.number_of_files = None;
        self.total_size = None;
        self.files_calculated = false;
        // keep the allocation for the next scan
        self.files.clear();
    }

    fn total_size(&mut self) -> u64 {
        if self.total_size.is_none() {
            // scan() computes the size in the same pass as the file list
            let _ = self.files();
        }
        self.total_size.unwrap_or(0)
    }

    fn files(&mut self) -> &[PathBuf] {
        if !self.files_calculated {
            self.scan();
        }
        &self.files
    }

    fn items(&mut self) -> &[PathBuf] {
        // shell out to files() here
        self.files()
    }

    fn number_of_items(&mut self) -> usize {
        self.files().len()
    }
}

#[cfg(test)]
mod libtests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn test_bin_cache_scan_and_missing_dir() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("tool-a"), vec![0_u8; 100]).unwrap();
        fs::write(tmp.path().join("tool-b"), vec![0_u8; 23]).unwrap();
        fs::create_dir(tmp.path().join("not-a-binary")).unwrap();

        let mut cache = BinaryCache::new(tmp.path().to_path_buf());
        assert_eq!(cache.files().len(), 2);
        assert_eq!(cache.number_of_files(), 2);
        assert_eq!(cache.total_size(), 123);

        // a missing bin directory is empty, not a panic (used to abort)
        let mut missing = BinaryCache::new(tmp.path().join("nope"));
        assert!(missing.files().is_empty());
        assert_eq!(missing.number_of_files(), 0);
        assert_eq!(missing.total_size(), 0);
    }
}

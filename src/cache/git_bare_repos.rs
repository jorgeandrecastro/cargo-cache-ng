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

use crate::cache::caches::{walkdir_entry_file_len, Cache};

use walkdir::WalkDir;

pub(crate) struct GitRepoCache {
    path: PathBuf,
    total_size: Option<u64>,
    files_calculated: bool,
    files: Vec<PathBuf>,
    items_calculated: bool,
    items_sorted: bool,
    items: Vec<PathBuf>,
    number_of_items: Option<usize>,
}

impl GitRepoCache {
    /// single pass over the git-db directory: fills the file list and the
    /// total size together (one `stat()` per file). unreadable or vanished
    /// entries (concurrent `cargo` activity) are skipped instead of panicking.
    fn scan_files(&mut self) {
        let mut files = Vec::new();
        let mut size = 0_u64;
        // walk the path directly instead of allocating via `display().to_string()`
        for entry in WalkDir::new(&self.path)
            .into_iter()
            .filter_map(Result::ok)
        {
            if let Some(len) = walkdir_entry_file_len(&entry) {
                size += len;
                files.push(entry.into_path());
            }
        }
        self.total_size = Some(size);
        self.files = files;
        self.files_calculated = true;
    }
}

impl Cache for GitRepoCache {
    fn new(path: PathBuf) -> Self {
        // calculate as needed
        Self {
            path,
            total_size: None,
            files_calculated: false,
            files: Vec::new(),
            items_calculated: false,
            items_sorted: false,
            items: Vec::new(),
            number_of_items: None,
        }
    }

    fn invalidate(&mut self) {
        self.total_size = None;
        self.files_calculated = false;
        self.items_calculated = false;
        self.items_sorted = false;
        self.number_of_items = None;
        // keep the allocations for the next scan
        self.files.clear();
        self.items.clear();
    }

    fn total_size(&mut self) -> u64 {
        if let Some(total_size) = self.total_size {
            total_size
        } else {
            // scan_files() computes the size in the same pass as the file list
            let _ = self.files();
            self.total_size.unwrap_or(0)
        }
    }

    // all files of this cache
    fn files(&mut self) -> &[PathBuf] {
        if !self.files_calculated {
            self.scan_files();
        }
        &self.files
    }

    // list of bare git repos
    fn items(&mut self) -> &[PathBuf] {
        if !self.items_calculated {
            // `file_type()` avoids a `stat()` per entry; only symlinks need one.
            // a missing/unreadable directory simply yields an empty list.
            self.items = fs::read_dir(&self.path)
                .map(|entries| {
                    entries
                        .filter_map(Result::ok)
                        .filter(|entry| match entry.file_type() {
                            Ok(ft) if ft.is_dir() => true,
                            Ok(ft) if ft.is_symlink() => entry.path().is_dir(),
                            _ => false,
                        })
                        .map(|entry| entry.path())
                        .collect()
                })
                .unwrap_or_default();
            self.items_calculated = true;
            self.items_sorted = false;
        }
        &self.items
    }

    // number of bare git repos
    fn number_of_items(&mut self) -> usize {
        if let Some(items_count) = self.number_of_items {
            return items_count;
        }

        let count = self.items().len();
        self.number_of_items = Some(count);
        count
    }
}

#[cfg(test)]
mod libtests {
    use super::*;
    use crate::cache::caches::Cache as _;
    use pretty_assertions::assert_eq;
    use std::fs as stdfs;

    #[test]
    fn test_files_are_cached_until_invalidated() {
        // regression test: `files_calculated` used to never be set, so the
        // whole git-db tree was re-walked on every single files() call
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("db");
        stdfs::create_dir_all(root.join("repo").join("objects")).unwrap();
        stdfs::write(root.join("repo").join("objects").join("pack"), vec![0_u8; 42]).unwrap();

        let mut cache = GitRepoCache::new(root.clone());
        assert_eq!(cache.files().len(), 1);
        assert_eq!(cache.total_size(), 42);

        // a file appearing now must not show up until invalidation
        stdfs::write(root.join("repo").join("extra"), vec![0_u8; 1]).unwrap();
        assert_eq!(cache.files().len(), 1);
        assert_eq!(cache.total_size(), 42);

        cache.invalidate();
        assert_eq!(cache.files().len(), 2);
        assert_eq!(cache.total_size(), 43);
    }

    #[test]
    fn test_missing_directory_is_empty_not_a_panic() {
        let mut cache = GitRepoCache::new(PathBuf::from("/definitely/not/a/real/path"));
        assert!(cache.files().is_empty());
        assert_eq!(cache.total_size(), 0);
        assert!(cache.items().is_empty());
        assert_eq!(cache.number_of_items(), 0);
    }
}

impl GitRepoCache {
    pub(crate) fn items_sorted(&mut self) -> &[PathBuf] {
        let _ = self.items(); // prime cache
        if !self.items_sorted {
            self.items.sort_unstable(); // paths are unique, stability is useless
            self.items_sorted = true;
        }
        &self.items
    }
}

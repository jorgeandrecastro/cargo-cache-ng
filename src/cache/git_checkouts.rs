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

use crate::cache::caches::Cache;

use rayon::prelude::*;
use walkdir::WalkDir;

pub(crate) struct GitCheckoutCache {
    path: PathBuf,
    total_size: Option<u64>,
    files_calculated: bool,
    files: Vec<PathBuf>,
    items_calculated: bool,
    items_sorted: bool,
    items: Vec<PathBuf>,
    number_of_items: Option<usize>,
}

impl GitCheckoutCache {
    /// `true` if `entry` (from `read_dir`) is a directory, following symlinks.
    /// uses the already-known `file_type()`; only symlinks need the extra `stat()`.
    fn entry_is_dir(entry: &fs::DirEntry) -> bool {
        match entry.file_type() {
            Ok(ft) if ft.is_dir() => true,
            Ok(ft) if ft.is_symlink() => entry.path().is_dir(),
            _ => false,
        }
    }

    /// walks one checkout and returns (all entries, total size of those
    /// entries). as before, every existing entry counts towards the size
    /// (files and directories alike, symlinks resolved).
    fn scan_checkout(root: &std::path::Path) -> (Vec<PathBuf>, u64) {
        let mut files = Vec::new();
        let mut size = 0_u64;
        // walk the path directly instead of allocating via `display().to_string()`
        for entry in WalkDir::new(root).into_iter().filter_map(Result::ok) {
            if let Ok(md) = fs::metadata(entry.path()) {
                size += md.len();
                files.push(entry.into_path());
            }
        }
        (files, size)
    }

    /// single pass over the checkouts: fills the file list and the total
    /// size together (one `stat()` per entry, checkouts walked in parallel).
    /// only entries inside a checkout directory count towards the size;
    /// stray files directly in `git/checkouts` are ignored, as before.
    /// unreadable or vanished entries (concurrent `cargo` activity) are
    /// skipped instead of panicking.
    fn scan_files(&mut self) {
        // clone the (few) item paths so the scans below can borrow freely
        let checkouts: Vec<PathBuf> = self.items().to_vec();
        let results: Vec<(Vec<PathBuf>, u64)> = checkouts
            .par_iter()
            .map(|checkout| Self::scan_checkout(checkout))
            .collect();

        let total_files: usize = results.iter().map(|(f, _)| f.len()).sum();
        let mut files = Vec::with_capacity(total_files);
        let mut size = 0_u64;
        for (f, s) in results {
            files.extend(f);
            size += s;
        }
        self.total_size = Some(size);
        self.files = files;
        self.files_calculated = true;
    }
}

impl Cache for GitCheckoutCache {
    fn new(path: PathBuf) -> Self {
        // lazy cache, compute only as needed and save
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
    // all files inside the cache
    fn files(&mut self) -> &[PathBuf] {
        if !self.files_calculated {
            self.scan_files();
        }
        &self.files
    }

    // all "items" inside the cache (item == a git checkout)
    fn items(&mut self) -> &[PathBuf] {
        if !self.items_calculated {
            // need to take 2 levels into account: <repo>/<checkout-sha>
            // a repo that cannot be read (missing, vanished, no permission)
            // is simply skipped instead of aborting the whole run.
            let mut items = Vec::new();
            if let Ok(repos) = fs::read_dir(&self.path) {
                for repo in repos.filter_map(Result::ok).filter(Self::entry_is_dir) {
                    if let Ok(checkouts) = fs::read_dir(repo.path()) {
                        items.extend(
                            checkouts
                                .filter_map(Result::ok)
                                .filter(Self::entry_is_dir)
                                .map(|entry| entry.path()),
                        );
                    }
                }
            }
            self.items = items;
            self.items_calculated = true;
            self.items_sorted = false;
        }
        &self.items
    }

    fn number_of_items(&mut self) -> usize {
        if let Some(items_count) = self.number_of_items {
            return items_count;
        }

        let count = self.items().len();
        self.number_of_items = Some(count);
        count
    }
}

impl GitCheckoutCache {
    pub(crate) fn items_sorted(&mut self) -> &[PathBuf] {
        let _ = self.items(); // prime cache
        if !self.items_sorted {
            self.items.sort_unstable(); // paths are unique, stability is useless
            self.items_sorted = true;
        }
        &self.items
    }
}

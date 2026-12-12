// Copyright 2017-2020 Matthias Krüger. See the COPYRIGHT
// file at the top-level directory of this distribution.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

use std::path::PathBuf;

use crate::cache::caches::{
    RegistrySubCache, RegistrySuperCache, get_cache_name, registry_dirs, walkdir_entry_file_len,
};

use rayon::prelude::*;
use walkdir::WalkDir;

/// describes a single index of a crate registry index
pub(crate) struct RegistryIndex {
    /// the name of the index
    name: String,
    /// the path of the root dir of the index, this is unique
    path: PathBuf,
    /// total size of the index, computed on-demand
    size: Option<u64>,
    /// number of files of the cache
    number_of_files: Option<usize>,
    /// flag to check if we have already calculated the files
    files_calculated: bool, // TODO: make this Option<Vec<PathBuf>>
    /// is `files` already sorted? avoids re-sorting on every call
    files_sorted: bool,
    /// list of files contained in the index
    files: Vec<PathBuf>,
}

impl RegistryIndex {
    /// single pass over the index directory: fills the file list, the file
    /// count and the total size together (one `stat()` per file). unreadable
    /// or vanished entries (concurrent `cargo` activity) are skipped instead
    /// of panicking. as before, `files` contains every walked entry, while
    /// only regular files count towards the size.
    fn scan(&mut self) {
        let mut files = Vec::new();
        let mut size = 0_u64;
        // walk the path directly instead of allocating via `display().to_string()`
        for entry in WalkDir::new(&self.path).into_iter().filter_map(Result::ok) {
            size += walkdir_entry_file_len(&entry).unwrap_or(0);
            files.push(entry.into_path());
        }
        self.number_of_files = Some(files.len());
        self.size = Some(size);
        self.files = files;
        self.files_calculated = true;
        self.files_sorted = false;
    }
}

impl RegistrySubCache for RegistryIndex {
    /// create a new empty `RegistryIndex`
    fn new(path: PathBuf) -> Self {
        Self {
            name: get_cache_name(&path),
            path,
            size: None,
            number_of_files: None,
            files_calculated: false,
            files_sorted: false,
            files: vec![],
        }
    }

    // returns the name of the registry
    fn name(&self) -> &str {
        &self.name
    }

    fn path(&self) -> &PathBuf {
        &self.path
    }

    /// invalidate the cache
    #[inline]
    fn invalidate(&mut self) {
        self.size = None;
        self.files_calculated = false;
        self.files_sorted = false;
        self.number_of_files = None;
        // keep the allocation for the next scan
        self.files.clear();
    }

    fn total_size(&mut self) -> u64 {
        if self.size.is_none() {
            // scan() computes the size in the same pass as the file list
            let _ = self.files();
        }
        self.size.unwrap_or(0)
    }

    // return a slice of files belonging to this cache
    fn files(&mut self) -> &[PathBuf] {
        if !self.files_calculated {
            self.scan();
        }
        &self.files
    }

    // number of files of the cache
    fn number_of_files(&mut self) -> usize {
        if let Some(number) = self.number_of_files {
            number
        } else {
            // prime the cache; this sets number_of_files
            self.files().len()
        }
    }

    // sort the saved files (only once) and return them
    fn files_sorted(&mut self) -> &[PathBuf] {
        let _ = self.files(); // prime cache
        if !self.files_sorted {
            self.files.sort_unstable(); // paths are unique, stability is useless
            self.files_sorted = true;
        }
        &self.files
    }

    // note: it does not really make sense to have
    // items()
    // and
    // number_of_items()
    // here since the registry index does not contain any items besides "files"
    // and these are already covered
    fn items(&mut self) -> &[PathBuf] {
        &[]
    }

    // see above
    fn number_of_items(&mut self) -> usize {
        0
    }
}

pub(crate) struct RegistryIndicesCache {
    /// root path of the cache
    #[allow(unused)]
    path: PathBuf,
    /// list of indices (from alternative registries or so)
    indices: Vec<RegistryIndex>,
    /// number of indices found
    #[allow(unused)]
    number_of_indices: usize,
    /// total size of all indices combined
    total_size: Option<u64>,
    /// number of files of all indices combined
    total_number_of_files: Option<usize>,
    /// have we calculated `indices_paths`?
    items_calculated: bool,
    /// indices but as paths
    indices_paths: Vec<PathBuf>,
}

impl RegistrySuperCache for RegistryIndicesCache {
    type SubCache = RegistryIndex;

    /// create a new empty `RegistryIndexCache`
    fn new(path: PathBuf) -> Self {
        // empty if the directory does not exist or cannot be read;
        // `registry_dirs()` checks names and directory-ness via the
        // already-known `file_type()`, without panicking on odd entries
        let indices = registry_dirs(&path)
            .into_iter()
            .map(RegistryIndex::new)
            .collect::<Vec<RegistryIndex>>();

        Self {
            path,
            number_of_indices: indices.len(),
            indices,
            total_number_of_files: None,
            total_size: None,
            items_calculated: false,
            indices_paths: Vec::new(),
        }
    }

    fn caches(&mut self) -> &mut Vec<Self::SubCache> {
        &mut self.indices
    }

    fn invalidate(&mut self) {
        self.number_of_indices = self.indices.len();
        self.total_size = None;
        self.total_number_of_files = None;
        self.items_calculated = false;
        // keep the allocation for the next rebuild
        self.indices_paths.clear();
        self.indices
            .iter_mut()
            .for_each(RegistrySubCache::invalidate);
    }

    fn files(&mut self) -> Vec<PathBuf> {
        // prime all subcaches first so the result can be allocated exactly once
        let total: usize = self
            .indices
            .iter_mut()
            .map(|index| index.files().len())
            .sum();
        let mut all_files = Vec::with_capacity(total);
        for index in &mut self.indices {
            // copy straight from the slice, no intermediate Vec per index
            all_files.extend_from_slice(index.files());
        }
        all_files
    }

    fn files_sorted(&mut self) -> Vec<PathBuf> {
        let mut files_sorted = self.files();
        files_sorted.sort_unstable(); // paths are unique, stability is useless
        files_sorted
    }

    // total size of all indices combined
    fn total_size(&mut self) -> u64 {
        if let Some(size) = self.total_size {
            size
        } else {
            // indices are independent: compute them in parallel
            let total_size: u64 = self
                .indices
                .par_iter_mut()
                .map(RegistrySubCache::total_size)
                .sum();
            self.total_size = Some(total_size);
            total_size
        }
    }
    fn number_of_subcaches(&mut self) -> usize {
        self.indices.len()
    }

    fn total_number_of_files(&mut self) -> usize {
        if let Some(number) = self.total_number_of_files {
            number
        } else {
            let number: usize = self
                .indices
                .par_iter_mut()
                .map(RegistrySubCache::number_of_files)
                .sum();
            self.total_number_of_files = Some(number);
            number
        }
    }

    fn items(&mut self) -> &[PathBuf] {
        if !self.items_calculated {
            self.indices_paths = self
                .indices
                .iter()
                .map(|index| index.path().clone())
                .collect();
            self.items_calculated = true;
        }
        &self.indices_paths
    }

    // see above
    fn number_of_items(&mut self) -> usize {
        self.indices.len()
    }
}

#[cfg(test)]
mod libtests {
    use super::*;
    use pretty_assertions::assert_eq;
    use std::fs;

    #[test]
    fn test_total_number_of_files_counts_files_not_bytes() {
        // regression test: total_number_of_files() used to sum the byte sizes
        // (and was never cached), returning nonsense instead of a file count
        let tmp = tempfile::tempdir().unwrap();
        let index_root = tmp.path().join("index");
        let idx = index_root.join("github.com-1ecc6299db9ec823");
        fs::create_dir_all(idx.join("ab").join("cd")).unwrap();
        fs::write(
            idx.join("ab").join("cd").join("some-crate"),
            vec![0_u8; 1000],
        )
        .unwrap();
        fs::write(idx.join("config.json"), vec![0_u8; 10]).unwrap();

        let mut caches = RegistryIndicesCache::new(index_root);
        assert_eq!(caches.number_of_subcaches(), 1);
        // walkdir entries: root, ab, ab/cd, the crate file, config.json
        assert_eq!(caches.total_number_of_files(), 5);
        assert_eq!(caches.total_size(), 1010);
        // cached on the second call, same result
        assert_eq!(caches.total_number_of_files(), 5);
    }

    #[test]
    fn test_missing_index_dir_is_empty_not_a_panic() {
        let mut caches = RegistryIndicesCache::new(PathBuf::from("/definitely/not/a/path"));
        assert_eq!(caches.number_of_subcaches(), 0);
        assert_eq!(caches.total_size(), 0);
        assert_eq!(caches.total_number_of_files(), 0);
    }
}

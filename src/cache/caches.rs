// Copyright 2017-2020 Matthias Krüger. See the COPYRIGHT
// file at the top-level directory of this distribution.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

// TODO: add remove_all() and remove_item() method?

use std::fs;
use std::path::{Path, PathBuf};

// this is impl'd by the bin, git_bare_repos and git_checkouts cache
pub(crate) trait Cache {
    /// creates a new cache object
    fn new(path: PathBuf) -> Self;

    /// invalidates the cache
    fn invalidate(&mut self);

    /// total size of the cache
    fn total_size(&mut self) -> u64;

    /// list of files of the cache
    fn files(&mut self) -> &[PathBuf];

    /// items, for example git repos or checkouts
    fn items(&mut self) -> &[PathBuf];

    // number of items
    fn number_of_items(&mut self) -> usize;
}

// the following two traits deal with the registry caches:
// registry indices, registry pkg source and registry sources

/// this is a super cache that is used to hold and access multiple subcaches
/// example: `RegistrySuperCache`: `RegistryIndices`
/// or `RegistrySubCache`: `RegistryIndex`
pub(crate) trait RegistrySuperCache {
    type SubCache;

    /// creates a new supercache object
    fn new(path: PathBuf) -> Self;

    /// invalidates all contained subcaches
    fn invalidate(&mut self);

    /// returns a list of subcaches, (items that impl `RegistrySubCache` trait)
    fn caches(&mut self) -> &mut Vec<Self::SubCache>;

    /// list of files of all subcaches
    fn files(&mut self) -> Vec<PathBuf>;

    /// list of files of all subcaches, sorted
    fn files_sorted(&mut self) -> Vec<PathBuf>;

    /// total size of all subcaches
    fn total_size(&mut self) -> u64;

    /// number of subcaches the supercache holds
    fn number_of_subcaches(&mut self) -> usize;

    /// total number of files over all subcaches
    fn total_number_of_files(&mut self) -> usize;

    /// items, for example git repos or checkouts
    fn items(&mut self) -> &[PathBuf];

    // number of items
    fn number_of_items(&mut self) -> usize;
}

/// a subcache, each registry is represented as a subcache
pub(crate) trait RegistrySubCache {
    /// create a new subcache
    fn new(path: PathBuf) -> Self;

    /// /returns the name of the registry
    fn name(&self) -> &str;

    /// invalidates the cache
    fn invalidate(&mut self);

    /// total size of the cache
    fn total_size(&mut self) -> u64;

    /// list of files contained in the cache
    fn files(&mut self) -> &[PathBuf];

    /// number of files in the cache
    fn number_of_files(&mut self) -> usize;

    /// sorted list of the files
    fn files_sorted(&mut self) -> &[PathBuf];

    /// path of the cache
    fn path(&self) -> &PathBuf;

    /// the items we care about, for registry pkg cache, this is foo.crate,
    /// for registry src cache this is the foo-1.2.3 directory
    /// unsorted!
    fn items(&mut self) -> &[PathBuf];

    // number of items
    fn number_of_items(&mut self) -> usize;
}

/// get the name of a cache directory from a path.
/// if the full path is bla/github.com-1ecc6299db9ec823, we return github.com
/// a name without a `-<hash>` suffix is returned unchanged.
pub(crate) fn get_cache_name(path: &Path) -> String {
    // last path element: bla/github.com-1ecc6299db9ec823 -> github.com-1ecc6299db9ec823
    let last = path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    // drop the trailing "-<hash>" (no allocation of an intermediate Vec)
    let name = last.rsplit_once('-').map_or(&*last, |(name, _hash)| name);
    name.to_string()
}

/// length of a regular file behind a `walkdir` entry, following symlinks to files.
/// `None` for directories, broken symlinks and entries that vanished while walking
/// (e.g. a concurrent `cargo build` modifying the cache).
/// uses the already-known file type: one `stat()` only, and only for files/symlinks.
pub(crate) fn walkdir_entry_file_len(entry: &walkdir::DirEntry) -> Option<u64> {
    let file_type = entry.file_type();
    if file_type.is_file() {
        entry.metadata().ok().map(|m| m.len())
    } else if file_type.is_symlink() {
        fs::metadata(entry.path())
            .ok()
            .filter(fs::Metadata::is_file)
            .map(|m| m.len())
    } else {
        None
    }
}

/// same as [`walkdir_entry_file_len`], for entries of a plain `fs::read_dir`.
pub(crate) fn std_entry_file_len(entry: &fs::DirEntry) -> Option<u64> {
    let file_type = entry.file_type().ok()?;
    if file_type.is_file() {
        entry.metadata().ok().map(|m| m.len())
    } else if file_type.is_symlink() {
        fs::metadata(entry.path())
            .ok()
            .filter(fs::Metadata::is_file)
            .map(|m| m.len())
    } else {
        None
    }
}

/// lists the registry directories (`github.com-1ecc6299db9ec823`, ...) found in `path`,
/// sorted so that the output is deterministic.
/// returns an empty list if `path` does not exist or cannot be read.
///
/// the cheap name check runs first, and `DirEntry::file_type()` avoids a `stat()` per entry
/// on most platforms. Only symlinks need the extra `stat()` (to follow them).
pub(crate) fn registry_dirs(path: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(path) else {
        return Vec::new();
    };

    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.contains('-'))
        })
        .filter(|entry| match entry.file_type() {
            Ok(ft) if ft.is_dir() => true,
            Ok(ft) if ft.is_symlink() => entry.path().is_dir(),
            _ => false,
        })
        .map(|entry| entry.path())
        .collect();

    dirs.sort_unstable();
    dirs
}

#[cfg(test)]
mod libtests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn test_get_cache_name() {
        // the trailing "-<hash>" is dropped
        assert_eq!(
            get_cache_name(Path::new("registry/index/github.com-1ecc6299db9ec823")),
            "github.com"
        );
        // a name without a hash suffix is returned unchanged (not empty)
        assert_eq!(
            get_cache_name(Path::new("registry/index/my-registry")),
            "my"
        );
        assert_eq!(
            get_cache_name(Path::new("registry/index/plainname")),
            "plainname"
        );
        // no file name at all
        assert_eq!(get_cache_name(Path::new("/")), "");
    }
}

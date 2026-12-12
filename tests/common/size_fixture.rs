use humansize::{DECIMAL, FormatSize};
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;

pub(crate) fn file_size(root: &Path) -> u64 {
    WalkDir::new(root)
        .into_iter()
        .map(|entry| entry.unwrap())
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| entry.metadata().unwrap().len())
        .sum()
}

pub(crate) fn entries(root: &Path) -> Vec<String> {
    let mut names: Vec<_> = WalkDir::new(root)
        .min_depth(2)
        .max_depth(2)
        .into_iter()
        .map(|entry| entry.unwrap().file_name().to_str().unwrap().to_owned())
        .collect();
    names.sort();
    names
}

pub(crate) fn assert_summary_line(output: &str, label: &str, size: u64) {
    let line = output
        .lines()
        .find(|line| line.trim_start().starts_with(label))
        .unwrap_or_else(|| panic!("missing {label:?} in:\n{output}"));
    let displayed_size = line.trim_start().strip_prefix(label).unwrap().trim();
    assert_eq!(
        displayed_size.split_whitespace().collect::<Vec<_>>(),
        size.format_size(DECIMAL)
            .split_whitespace()
            .collect::<Vec<_>>(),
        "{line}"
    );
}

pub(crate) fn setup() -> (tempfile::TempDir, PathBuf, Vec<String>) {
    let temp_dir = tempfile::tempdir().unwrap();
    let cargo_home = temp_dir.path().join("cargo-home");
    let project = temp_dir.path().join("size-test");
    let fixture = Path::new("tests/size_test");
    std::fs::create_dir_all(project.join("src")).unwrap();
    for path in ["Cargo.toml", "Cargo.lock", "src/lib.rs"] {
        std::fs::copy(fixture.join(path), project.join(path)).unwrap();
    }

    let fetch = Command::new("cargo")
        .arg("fetch")
        .current_dir(&project)
        .env("CARGO_HOME", &cargo_home)
        .output()
        .expect("failed to run cargo fetch");
    assert!(
        fetch.status.success(),
        "cargo fetch failed:\n{}",
        String::from_utf8_lossy(&fetch.stderr)
    );

    let metadata = cargo_metadata::MetadataCommand::new()
        .manifest_path(project.join("Cargo.toml"))
        .env("CARGO_HOME", &cargo_home)
        .exec()
        .expect("failed to read test project metadata");
    let mut expected_sources: Vec<_> = metadata
        .packages
        .iter()
        .filter(|package| package.source.is_some())
        .map(|package| format!("{}-{}", package.name, package.version))
        .collect();
    expected_sources.sort();
    assert!(
        !expected_sources.is_empty(),
        "fixture has no registry packages"
    );
    (temp_dir, cargo_home, expected_sources)
}

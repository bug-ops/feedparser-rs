//! Locating the example binaries that the tests run, refusing stale ones (#793).

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use std::path::{Path, PathBuf};

/// The path of the built example `name`; panics when it is missing or stale.
///
/// Looks above the test binary, whose depth depends on the Cargo build layout.
pub fn example(name: &str) -> PathBuf {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .expect("test binary path")
        .ancestors()
        .map(|dir| dir.join("examples").join(&file))
        .find(|path| path.is_file())
        .filter(|binary| !is_stale(binary, &sources(binary, name)))
        .ok_or(name)
        .expect(
            "missing or stale example binary; \
             build it with `cargo build -p feedparser-rs --all-features --examples`",
        )
}

/// What Cargo compiled into the example, or its own source when there is no dep-info file.
fn sources(binary: &Path, name: &str) -> Vec<PathBuf> {
    let dep_info = binary.with_extension("d");
    if dep_info.is_file() {
        dep_sources(&std::fs::read_to_string(dep_info).expect("read the dep-info file"))
    } else {
        let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
        vec![examples.join(name).with_extension("rs")]
    }
}

/// Parses a Cargo dep-info line, `target: source source`, with a space in a path written `\ `.
pub fn dep_sources(dep_info: &str) -> Vec<PathBuf> {
    let Some((_, sources)) = dep_info
        .lines()
        .next()
        .and_then(|line| line.split_once(": "))
    else {
        return Vec::new();
    };
    // NUL cannot occur in a path, so it stands for an escaped space during the split.
    sources
        .replace("\\ ", "\0")
        .split(' ')
        .filter(|source| !source.is_empty())
        .map(|source| PathBuf::from(source.replace('\0', " ")))
        .collect()
}

/// A source that is newer than the binary, or gone, means the binary was not built from it.
pub fn is_stale(binary: &Path, sources: &[PathBuf]) -> bool {
    let modified = |path: &Path| std::fs::metadata(path).and_then(|file| file.modified());
    let built = modified(binary).expect("binary modification time");
    sources.is_empty()
        || !sources
            .iter()
            .all(|source| modified(source).is_ok_and(|changed| changed <= built))
}

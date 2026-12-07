//! Stage 1: turn the input arguments into one deterministic file list.

use crate::error::{Error, Result};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Discovery rules.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// Descend into subdirectories (default: on).
    pub recursive: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { recursive: true }
    }
}

/// One input argument: a file or a directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputRoot {
    pub path: PathBuf,
    pub is_dir: bool,
}

/// One discovered file together with the input root it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discovered {
    /// Index into [`Discovery::inputs`].
    pub root: usize,
    pub path: PathBuf,
}

/// The result of discovery.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Discovery {
    pub inputs: Vec<InputRoot>,
    pub files: Vec<Discovered>,
}

impl Discovery {
    /// The input roots, in command line order.
    pub fn roots(&self) -> &[InputRoot] {
        &self.inputs
    }
}

/// `true` for `.ass` and `.ssa`, case-insensitively.
pub fn is_supported(path: &Path) -> bool {
    match path.extension().and_then(OsStr::to_str) {
        Some(extension) => {
            extension.eq_ignore_ascii_case("ass") || extension.eq_ignore_ascii_case("ssa")
        }
        None => false,
    }
}

/// Hidden names start with a dot (files and directories alike).
fn is_hidden(name: &OsStr) -> bool {
    name.to_string_lossy().starts_with('.')
}

/// Expands every input argument into a sorted, duplicate-free file list.
///
/// Directory entries are skipped when they are hidden, symbolic links or
/// lack a supported extension. Every invalid input argument is reported;
/// discovery fails without producing a partial list.
pub fn discover(inputs: &[PathBuf], options: &Options) -> Result<Discovery> {
    let mut discovery = Discovery::default();
    let mut errors: Vec<String> = Vec::new();
    let mut files: Vec<Discovered> = Vec::new();

    for (index, path) in inputs.iter().enumerate() {
        let metadata = match std::fs::metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                errors.push(format!("input path not found: {}", path.display()));
                continue;
            }
            Err(error) => {
                errors.push(format!("cannot inspect '{}': {error}", path.display()));
                continue;
            }
        };

        if metadata.is_dir() {
            discovery.inputs.push(InputRoot {
                path: path.clone(),
                is_dir: true,
            });
            walk(path, options, index, &mut files, &mut errors);
        } else if metadata.is_file() {
            if !is_supported(path) {
                errors.push(format!(
                    "unsupported input file (expected .ass or .ssa): {}",
                    path.display()
                ));
                continue;
            }
            discovery.inputs.push(InputRoot {
                path: path.clone(),
                is_dir: false,
            });
            files.push(Discovered {
                root: index,
                path: path.clone(),
            });
        } else {
            errors.push(format!(
                "input path is neither a file nor a directory: {}",
                path.display()
            ));
        }
    }

    if !errors.is_empty() {
        return Err(Error::msg(format!(
            "discovery failed:\n  - {}",
            errors.join("\n  - ")
        )));
    }

    files.sort_by(|a, b| a.path.cmp(&b.path));
    discovery.files = dedup(files);
    Ok(discovery)
}

/// Keeps the first entry per canonical path, preserving sorted order.
fn dedup(files: Vec<Discovered>) -> Vec<Discovered> {
    let mut seen: Vec<PathBuf> = Vec::with_capacity(files.len());
    let mut unique = Vec::with_capacity(files.len());
    for file in files {
        let key = std::fs::canonicalize(&file.path).unwrap_or_else(|_| file.path.clone());
        if !seen.contains(&key) {
            seen.push(key);
            unique.push(file);
        }
    }
    unique
}

/// Collects the supported files of one directory.
fn walk(
    dir: &Path,
    options: &Options,
    root: usize,
    files: &mut Vec<Discovered>,
    errors: &mut Vec<String>,
) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            errors.push(format!(
                "cannot read directory '{}': {error}",
                dir.display()
            ));
            return;
        }
    };

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                errors.push(format!(
                    "cannot read directory '{}': {error}",
                    dir.display()
                ));
                return;
            }
        };
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                errors.push(format!(
                    "cannot inspect '{}': {error}",
                    entry.path().display()
                ));
                return;
            }
        };
        if file_type.is_symlink() || is_hidden(&entry.file_name()) {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            if options.recursive {
                walk(&path, options, root, files, errors);
            }
        } else if file_type.is_file() && is_supported(&path) {
            files.push(Discovered { root, path });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::batch::temp_dir;

    fn write(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, contents).unwrap();
    }

    fn names(discovery: &Discovery) -> Vec<String> {
        discovery
            .files
            .iter()
            .map(|file| file.path.to_string_lossy().replace('\\', "/"))
            .collect()
    }

    #[test]
    fn discovers_a_single_file() {
        let dir = temp_dir("one-file");
        write(&dir.join("in.ass"), "x");
        let found = discover(&[dir.join("in.ass")], &Options::default()).unwrap();
        assert_eq!(found.files.len(), 1);
        assert!(!found.inputs[0].is_dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_directory_finds_nothing() {
        let dir = temp_dir("empty");
        let found = discover(std::slice::from_ref(&dir), &Options::default()).unwrap();
        assert!(found.files.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recursive_is_the_default() {
        let dir = temp_dir("recursive");
        write(&dir.join("top.ass"), "x");
        write(&dir.join("nested/deep.ass"), "x");
        write(&dir.join("a/b/c.ass"), "x");

        let found = discover(std::slice::from_ref(&dir), &Options::default()).unwrap();
        assert_eq!(found.files.len(), 3, "must descend by default");

        let shallow = discover(std::slice::from_ref(&dir), &Options { recursive: false }).unwrap();
        assert_eq!(shallow.files.len(), 1, "must stop at the top level");
        assert!(names(&shallow)[0].ends_with("top.ass"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extensions_are_case_insensitive() {
        let dir = temp_dir("ext");
        write(&dir.join("a.ASS"), "x");
        write(&dir.join("b.Ssa"), "x");
        write(&dir.join("c.txt"), "x");
        write(&dir.join("d.ass.bak"), "x");

        let found = discover(std::slice::from_ref(&dir), &Options::default()).unwrap();
        assert_eq!(found.files.len(), 2, "only .ass and .ssa count");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hidden_files_and_directories_are_ignored() {
        let dir = temp_dir("hidden");
        write(&dir.join("visible.ass"), "x");
        write(&dir.join(".hidden.ass"), "x");
        write(&dir.join(".secret/inside.ass"), "x");

        let found = discover(std::slice::from_ref(&dir), &Options::default()).unwrap();
        assert_eq!(found.files.len(), 1);
        assert!(names(&found)[0].ends_with("visible.ass"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_paths_are_processed_once() {
        let dir = temp_dir("dupes");
        write(&dir.join("a/in.ass"), "x");
        let first = dir.join("a/in.ass");
        let second = dir.join("a").join(".").join("in.ass");

        let found = discover(&[first.clone(), second], &Options::default()).unwrap();
        assert_eq!(found.files.len(), 1, "the same file must be listed once");

        // The same directory twice behaves the same way.
        let found = discover(&[dir.join("a"), dir.join("a/")], &Options::default()).unwrap();
        assert_eq!(found.files.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mixed_arguments_are_supported() {
        let dir = temp_dir("mixed");
        write(&dir.join("loose.ass"), "x");
        write(&dir.join("subs/nested.ssa"), "x");

        let found = discover(
            &[dir.join("loose.ass"), dir.join("subs")],
            &Options::default(),
        )
        .unwrap();
        assert_eq!(found.files.len(), 2);
        assert!(!found.inputs[0].is_dir);
        assert!(found.inputs[1].is_dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn discovery_order_is_lexicographic() {
        let dir = temp_dir("order");
        for name in ["c.ass", "a.ass", "b.ass", "sub/z.ass", "sub/a.ass"] {
            write(&dir.join(name), "x");
        }
        let found = discover(std::slice::from_ref(&dir), &Options::default()).unwrap();
        let paths = names(&found);
        let mut sorted = paths.clone();
        sorted.sort();
        assert_eq!(paths, sorted, "files must come back in path order");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_inputs_are_reported_together() {
        let dir = temp_dir("invalid");
        write(&dir.join("notes.txt"), "x");

        let error = discover(
            &[dir.join("missing.ass"), dir.join("notes.txt")],
            &Options::default(),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("discovery failed"), "{error}");
        assert!(error.contains("not found"), "{error}");
        assert!(error.contains("unsupported"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn symbolic_links_are_not_followed() {
        let dir = temp_dir("symlink");
        write(&dir.join("real.ass"), "x");
        write(&dir.join("elsewhere/other.ass"), "x");
        std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("linked")).unwrap();
        std::os::unix::fs::symlink(dir.join("real.ass"), dir.join("alias.ass")).unwrap();

        let found = discover(std::slice::from_ref(&dir), &Options::default()).unwrap();
        let paths = names(&found);

        // Both real files are found, neither link is walked.
        assert_eq!(paths.len(), 2, "links must be skipped: {paths:?}");
        assert!(
            paths.iter().any(|path| path.ends_with("/real.ass")),
            "{paths:?}"
        );
        assert!(
            paths
                .iter()
                .any(|path| path.ends_with("/elsewhere/other.ass")),
            "{paths:?}"
        );
        assert!(
            !paths.iter().any(|path| path.ends_with("/alias.ass")),
            "a link to a file must not be listed: {paths:?}"
        );
        assert!(
            !paths.iter().any(|path| path.contains("/linked/")),
            "a link to a directory must not be walked: {paths:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn an_explicit_link_input_is_honoured() {
        let dir = temp_dir("explicit-link");
        write(&dir.join("real.ass"), "x");
        std::os::unix::fs::symlink(dir.join("real.ass"), dir.join("alias.ass")).unwrap();

        let found = discover(&[dir.join("alias.ass")], &Options::default()).unwrap();
        assert_eq!(found.files.len(), 1, "an explicit input is used as given");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

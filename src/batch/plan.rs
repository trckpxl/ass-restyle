//! Stage 2: assign an output path to every file and validate the
//! overwrite rules before anything is written.

use crate::batch::OutputLocation;
use crate::batch::discovery::{Discovered, Discovery, InputRoot};
use crate::error::{Error, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Planning rules for one run.
#[derive(Debug, Clone)]
pub struct Options {
    /// Explicit `-o` path, if any.
    pub output: Option<PathBuf>,
    /// Rewrite the input files.
    pub in_place: bool,
    /// `--overwrite` / `--force`.
    pub overwrite: bool,
    /// Write `<input>.bak` next to every input.
    pub backup: bool,
    /// The classic single-file invocation: an existing output is an
    /// error instead of a skip.
    pub strict_existing: bool,
}

/// One planned file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub input: PathBuf,
    pub output: PathBuf,
    /// `Some(reason)` when the file must not be written.
    pub skip: Option<&'static str>,
}

/// The complete execution plan.
#[derive(Debug, Clone)]
pub struct Plan {
    pub entries: Vec<Entry>,
    pub location: OutputLocation,
}

/// The default output of a single input file: `<stem>_restyled<ext>`.
pub fn default_output(input: &Path) -> PathBuf {
    let mut name = input.file_stem().unwrap_or_default().to_os_string();
    name.push("_restyled");
    match input.extension() {
        Some(extension) => {
            name.push(".");
            name.push(extension);
        }
        None => name.push(".ass"),
    }
    input.with_file_name(name)
}

/// `<dir>` becomes `<dir>.restyled`, as a sibling of the input directory.
pub fn restyled_dir(dir: &Path) -> Result<PathBuf> {
    let base = match dir.file_name() {
        Some(_) => dir.to_path_buf(),
        None => std::fs::canonicalize(dir).map_err(|source| Error::Read {
            path: dir.to_path_buf(),
            source,
        })?,
    };
    let name = base.file_name().ok_or_else(|| {
        Error::msg(format!(
            "cannot derive an output directory name from '{}'",
            dir.display()
        ))
    })?;
    let mut renamed = name.to_os_string();
    renamed.push(".restyled");
    Ok(base.with_file_name(renamed))
}

/// The `<input>.bak` path.
pub fn backup_path(input: &Path) -> PathBuf {
    let mut name = input.as_os_str().to_os_string();
    name.push(".bak");
    PathBuf::from(name)
}

/// Builds the plan, reporting every rule violation at once.
pub fn plan(discovery: &Discovery, options: &Options) -> Result<Plan> {
    let mut errors: Vec<String> = Vec::new();

    let mode = match output_mode(discovery, options) {
        Ok(mode) => mode,
        Err(error) => {
            errors.push(error);
            return Err(collect(errors));
        }
    };

    let multiple_roots = discovery.roots().len() > 1;
    let mut entries = Vec::with_capacity(discovery.files.len());
    for file in &discovery.files {
        let root = &discovery.roots()[file.root];
        let output = resolve_output(file, root, options, mode, multiple_roots);
        entries.push(Entry {
            input: file.path.clone(),
            output,
            skip: None,
        });
    }

    check_collisions(&entries, &mut errors);

    for entry in &mut entries {
        if entry.output == entry.input && !options.in_place && !options.overwrite {
            errors.push(format!(
                "refusing to overwrite the input file '{}' (use --in-place or --overwrite)",
                entry.input.display()
            ));
            continue;
        }
        if options.backup {
            let backup = backup_path(&entry.input);
            if backup.exists() && !options.overwrite {
                errors.push(format!(
                    "backup file already exists: {} (use --overwrite)",
                    backup.display()
                ));
                continue;
            }
        }
        if entry.output.exists() && entry.output != entry.input && !options.overwrite {
            if options.strict_existing {
                errors.push(format!(
                    "output file already exists: {} (use --overwrite)",
                    entry.output.display()
                ));
            } else {
                entry.skip = Some("output exists");
            }
        }
    }

    if !errors.is_empty() {
        return Err(collect(errors));
    }

    Ok(Plan {
        entries,
        location: location(discovery, options),
    })
}

fn collect(errors: Vec<String>) -> Error {
    Error::msg(format!("planning failed:\n  - {}", errors.join("\n  - ")))
}

/// Whether `-o` names a file or a directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputMode {
    File,
    Dir,
}

fn output_mode(
    discovery: &Discovery,
    options: &Options,
) -> std::result::Result<OutputMode, String> {
    let Some(output) = &options.output else {
        return Ok(OutputMode::Dir);
    };
    let as_dir = discovery.roots().len() > 1
        || discovery.roots().iter().any(|root| root.is_dir)
        || ends_with_separator(output);
    if as_dir {
        if output.exists() && !output.is_dir() {
            return Err(format!(
                "output path exists and is not a directory: {}",
                output.display()
            ));
        }
        return Ok(OutputMode::Dir);
    }
    Ok(OutputMode::File)
}

fn ends_with_separator(path: &Path) -> bool {
    let text = path.to_string_lossy();
    text.ends_with('/') || text.ends_with('\\')
}

fn resolve_output(
    file: &Discovered,
    root: &InputRoot,
    options: &Options,
    mode: OutputMode,
    multiple_roots: bool,
) -> PathBuf {
    if options.in_place {
        return file.path.clone();
    }
    let relative = relative_path(file, root);
    match &options.output {
        Some(output) if mode == OutputMode::File => output.clone(),
        Some(output) => {
            if multiple_roots && root.is_dir {
                match root_label(root) {
                    Some(label) => output.join(label).join(relative),
                    None => output.join(relative),
                }
            } else {
                output.join(relative)
            }
        }
        None => {
            if root.is_dir {
                match restyled_dir(&root.path) {
                    Ok(dir) => dir.join(relative),
                    Err(_) => default_output(&file.path),
                }
            } else {
                default_output(&file.path)
            }
        }
    }
}

/// The part of the input path below its root.
fn relative_path(file: &Discovered, root: &InputRoot) -> PathBuf {
    if root.is_dir {
        file.path
            .strip_prefix(&root.path)
            .map(Path::to_path_buf)
            .unwrap_or_else(|_| file.path.file_name().map(PathBuf::from).unwrap_or_default())
    } else {
        file.path.file_name().map(PathBuf::from).unwrap_or_default()
    }
}

/// The directory name used as a prefix for one root.
fn root_label(root: &InputRoot) -> Option<PathBuf> {
    root.path.file_name().map(PathBuf::from).or_else(|| {
        std::fs::canonicalize(&root.path)
            .ok()
            .and_then(|path| path.file_name().map(PathBuf::from))
    })
}

fn check_collisions(entries: &[Entry], errors: &mut Vec<String>) {
    let mut seen: HashMap<&Path, &Path> = HashMap::new();
    for entry in entries {
        match seen.get(entry.output.as_path()) {
            Some(first) => errors.push(format!(
                "output collision: '{}' would be written by both '{}' and '{}'",
                entry.output.display(),
                first.display(),
                entry.input.display()
            )),
            None => {
                seen.insert(entry.output.as_path(), entry.input.as_path());
            }
        }
    }
}

fn location(discovery: &Discovery, options: &Options) -> OutputLocation {
    if options.in_place {
        return OutputLocation::InPlace;
    }
    if let Some(output) = &options.output {
        return OutputLocation::Single(output.clone());
    }

    let mut destinations: Vec<PathBuf> = Vec::new();
    let mut has_dir_root = false;
    for root in discovery.roots() {
        if root.is_dir {
            has_dir_root = true;
            if let Ok(dir) = restyled_dir(&root.path) {
                push_unique(&mut destinations, dir);
            }
        } else {
            let parent = root
                .path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            push_unique(&mut destinations, parent);
        }
    }

    if !has_dir_root {
        return OutputLocation::BesideInputs;
    }
    destinations.sort();
    if destinations.len() == 1 {
        OutputLocation::Single(destinations.remove(0))
    } else {
        OutputLocation::Multiple(destinations)
    }
}

fn push_unique(list: &mut Vec<PathBuf>, path: PathBuf) {
    if !list.contains(&path) {
        list.push(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::batch::discovery::{Options as DiscoveryOptions, discover};
    use crate::batch::temp_dir;

    fn write(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, contents).unwrap();
    }

    fn plan_for(inputs: &[PathBuf], options: &Options) -> Result<Plan> {
        let discovery = discover(inputs, &DiscoveryOptions::default())?;
        plan(&discovery, options)
    }

    fn options() -> Options {
        Options {
            output: None,
            in_place: false,
            overwrite: false,
            backup: false,
            strict_existing: false,
        }
    }

    fn outputs(plan: &Plan) -> Vec<String> {
        plan.entries
            .iter()
            .map(|entry| entry.output.to_string_lossy().replace('\\', "/"))
            .collect()
    }

    #[test]
    fn single_file_output_is_a_sibling() {
        let dir = temp_dir("plan-one");
        write(&dir.join("in.ass"), "x");
        let plan = plan_for(&[dir.join("in.ass")], &options()).unwrap();
        let expected = dir
            .join("in_restyled.ass")
            .to_string_lossy()
            .replace('\\', "/");
        assert_eq!(outputs(&plan), vec![expected]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn single_directory_output_is_a_restyled_sibling() {
        let dir = temp_dir("plan-dir");
        write(&dir.join("subs/a.ass"), "x");
        write(&dir.join("subs/nested/b.ssa"), "x");
        let plan = plan_for(&[dir.join("subs")], &options()).unwrap();
        let paths = outputs(&plan);
        assert_eq!(paths.len(), 2);
        assert!(paths[0].ends_with("subs.restyled/a.ass"), "{paths:?}");
        assert!(
            paths[1].ends_with("subs.restyled/nested/b.ssa"),
            "{paths:?}"
        );
        assert_eq!(
            plan.location,
            OutputLocation::Single(dir.join("subs.restyled"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn multiple_roots_never_collide() {
        let dir = temp_dir("plan-multi");
        write(&dir.join("s1/ep.ass"), "x");
        write(&dir.join("s2/ep.ass"), "x");
        let plan = plan_for(&[dir.join("s1"), dir.join("s2")], &options()).unwrap();
        let paths = outputs(&plan);
        assert_eq!(paths.len(), 2);
        assert_ne!(paths[0], paths[1]);
        assert!(paths[0].ends_with("s1.restyled/ep.ass"), "{paths:?}");
        assert!(paths[1].ends_with("s2.restyled/ep.ass"), "{paths:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn output_directory_keeps_the_relative_structure() {
        let dir = temp_dir("plan-outdir");
        write(&dir.join("s1/ep.ass"), "x");
        write(&dir.join("s1/nested/ep2.ass"), "x");
        let mut options = options();
        options.output = Some(dir.join("out"));
        let plan = plan_for(&[dir.join("s1")], &options).unwrap();
        let paths = outputs(&plan);
        assert!(paths[0].ends_with("out/ep.ass"), "{paths:?}");
        assert!(paths[1].ends_with("out/nested/ep2.ass"), "{paths:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn output_directory_prefixes_every_root() {
        let dir = temp_dir("plan-prefix");
        write(&dir.join("s1/ep.ass"), "x");
        write(&dir.join("s2/ep.ass"), "x");
        let mut options = options();
        options.output = Some(dir.join("out"));
        let plan = plan_for(&[dir.join("s1"), dir.join("s2")], &options).unwrap();
        let paths = outputs(&plan);
        assert!(paths[0].ends_with("out/s1/ep.ass"), "{paths:?}");
        assert!(paths[1].ends_with("out/s2/ep.ass"), "{paths:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn output_file_is_used_as_given() {
        let dir = temp_dir("plan-outfile");
        write(&dir.join("in.ass"), "x");
        let mut options = options();
        options.output = Some(dir.join("named.ass"));
        let plan = plan_for(&[dir.join("in.ass")], &options).unwrap();
        let expected = dir.join("named.ass").to_string_lossy().replace('\\', "/");
        assert_eq!(outputs(&plan), vec![expected]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn trailing_separator_means_directory() {
        let dir = temp_dir("plan-slash");
        write(&dir.join("in.ass"), "x");
        let mut options = options();
        options.output = Some(PathBuf::from(format!("{}/", dir.join("out").display())));
        let plan = plan_for(&[dir.join("in.ass")], &options).unwrap();
        assert!(outputs(&plan)[0].ends_with("out/in.ass"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn existing_output_is_skipped_in_batches() {
        let dir = temp_dir("plan-skip");
        write(&dir.join("a.ass"), "x");
        write(&dir.join("a_restyled.ass"), "x");
        write(&dir.join("b.ass"), "x");
        let plan = plan_for(&[dir.join("a.ass"), dir.join("b.ass")], &options()).unwrap();
        assert_eq!(plan.entries[0].skip, Some("output exists"));
        assert_eq!(plan.entries[1].skip, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn existing_output_is_an_error_in_single_file_mode() {
        let dir = temp_dir("plan-strict");
        write(&dir.join("in.ass"), "x");
        write(&dir.join("in_restyled.ass"), "x");
        let mut options = options();
        options.strict_existing = true;
        let error = plan_for(&[dir.join("in.ass")], &options)
            .unwrap_err()
            .to_string();
        assert!(error.contains("already exists"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn overwrite_clears_existing_outputs() {
        let dir = temp_dir("plan-overwrite");
        write(&dir.join("a.ass"), "x");
        write(&dir.join("a_restyled.ass"), "x");
        let mut options = options();
        options.overwrite = true;
        let plan = plan_for(&[dir.join("a.ass")], &options).unwrap();
        assert_eq!(plan.entries[0].skip, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn in_place_targets_the_input() {
        let dir = temp_dir("plan-inplace");
        write(&dir.join("a.ass"), "x");
        let mut options = options();
        options.in_place = true;
        let plan = plan_for(&[dir.join("a.ass")], &options).unwrap();
        assert_eq!(plan.entries[0].output, plan.entries[0].input);
        assert_eq!(plan.location, OutputLocation::InPlace);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn output_equal_to_input_is_refused() {
        let dir = temp_dir("plan-self");
        write(&dir.join("in.ass"), "x");
        let mut options = options();
        options.output = Some(dir.join("in.ass"));
        let error = plan_for(&[dir.join("in.ass")], &options)
            .unwrap_err()
            .to_string();
        assert!(error.contains("refusing to overwrite"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn colliding_outputs_are_reported_before_processing() {
        let dir = temp_dir("plan-collision");
        // `d/x_restyled.ass` (via the directory root) and `d.restyled/x.ass`
        // (as an explicit file) both resolve to the same output.
        write(&dir.join("d/x_restyled.ass"), "x");
        write(&dir.join("d.restyled/x.ass"), "x");

        let discovery = discover(
            &[dir.join("d"), dir.join("d.restyled/x.ass")],
            &DiscoveryOptions::default(),
        )
        .unwrap();
        let error = plan(&discovery, &options()).unwrap_err().to_string();
        assert!(error.contains("collision"), "{error}");

        // The same directory twice is de-duplicated instead.
        let discovery = discover(
            &[dir.join("d"), dir.join("d/")],
            &DiscoveryOptions::default(),
        )
        .unwrap();
        let plan = plan(&discovery, &options()).unwrap();
        assert_eq!(plan.entries.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_existing_backup_is_a_planning_error() {
        let dir = temp_dir("plan-backup");
        write(&dir.join("in.ass"), "x");
        write(&dir.join("in.ass.bak"), "x");
        let mut options = options();
        options.backup = true;
        let error = plan_for(&[dir.join("in.ass")], &options)
            .unwrap_err()
            .to_string();
        assert!(error.contains("backup file already exists"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

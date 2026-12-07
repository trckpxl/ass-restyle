//! Batch input support: discovery, planning, execution and reporting.
//!
//! The four stages are separate components so that each one can be
//! tested on its own:
//!
//! 1. [`discovery`] turns files and directories into one deterministic
//!    list of input files.
//! 2. [`plan`] assigns an output path to every file and validates the
//!    overwrite rules before anything is written.
//! 3. [`exec`] runs the existing single-file pipeline over the plan and
//!    collects per-file results.
//! 4. [`Summary`] reports the outcome.

pub mod discovery;
pub mod exec;
pub mod plan;

use std::path::PathBuf;

/// The outcome of one execution, printed as a short summary.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Summary {
    /// Unique input files found by discovery.
    pub total: usize,
    /// Files written successfully.
    pub processed: usize,
    /// Files that failed.
    pub failed: usize,
    /// Files not written (existing output, `--fail-fast` remainder).
    pub skipped: usize,
    /// Where the outputs went, for the report.
    pub output: OutputLocation,
}

/// Where a run writes its results.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum OutputLocation {
    /// A single directory or file.
    Single(PathBuf),
    /// Several directories, one per input root.
    Multiple(Vec<PathBuf>),
    /// Loose files written next to their inputs.
    #[default]
    BesideInputs,
    /// The input files themselves (`--in-place`).
    InPlace,
}

impl OutputLocation {
    fn describe(&self) -> String {
        match self {
            OutputLocation::Single(path) => path.display().to_string(),
            OutputLocation::Multiple(paths) => paths
                .iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join(", "),
            OutputLocation::BesideInputs => "next to the input files".to_string(),
            OutputLocation::InPlace => "in place (the input files)".to_string(),
        }
    }
}

impl Summary {
    /// `total = processed + failed + skipped` always holds.
    pub fn print(&self, quiet: bool) {
        if quiet {
            return;
        }
        println!(
            "files: {} total, {} processed, {} failed, {} skipped",
            self.total, self.processed, self.failed, self.skipped
        );
        println!("output: {}", self.output.describe());
    }
}

/// A unique temporary directory for one test.
#[cfg(test)]
pub(crate) fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "restyle-batch-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

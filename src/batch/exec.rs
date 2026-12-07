//! Stage 3: run the single-file pipeline over a plan and collect the
//! per-file results. Every file is processed independently, so one
//! failure never stops the rest unless `--fail-fast` says otherwise.

use crate::batch::plan::Plan;
use crate::error::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The result of executing a plan.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub processed: usize,
    pub failed: usize,
    pub skipped: usize,
    /// `(input, message)` for every failure, in execution order.
    pub failures: Vec<(PathBuf, String)>,
    /// Skip reason -> how many files, in insertion order.
    pub skips: Vec<(&'static str, usize)>,
}

impl Outcome {
    fn skip(&mut self, reason: &'static str) {
        self.skipped += 1;
        match self.skips.iter_mut().find(|(name, _)| *name == reason) {
            Some((_, count)) => *count += 1,
            None => self.skips.push((reason, 1)),
        }
    }
}

/// Executes every writable entry of `plan`.
///
/// `process` is the existing single-file pipeline, so batch results are
/// byte-identical to single-file results.
pub fn execute<F>(plan: &Plan, fail_fast: bool, verbose: bool, mut process: F) -> Outcome
where
    F: FnMut(&Path, &Path) -> Result<()>,
{
    let mut outcome = Outcome::default();
    let mut stopped = false;

    for entry in &plan.entries {
        if let Some(reason) = entry.skip {
            if verbose {
                eprintln!("skipped: {} ({reason})", entry.input.display());
            }
            outcome.skip(reason);
            continue;
        }
        if stopped {
            outcome.skip("not attempted (--fail-fast)");
            continue;
        }
        match process(&entry.input, &entry.output) {
            Ok(()) => outcome.processed += 1,
            Err(error) => {
                outcome.failed += 1;
                outcome
                    .failures
                    .push((entry.input.clone(), error.to_string()));
                eprintln!("error: {}: {error}", entry.input.display());
                if fail_fast {
                    stopped = true;
                }
            }
        }
    }

    if !verbose {
        for (reason, count) in &outcome.skips {
            eprintln!("skipped {count} files ({reason})");
        }
    }
    outcome
}

/// Groups the counts so the summary invariant can be asserted.
pub fn counts(outcome: &Outcome) -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    counts.insert("processed", outcome.processed);
    counts.insert("failed", outcome.failed);
    counts.insert("skipped", outcome.skipped);
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::batch::OutputLocation;
    use crate::batch::plan::Entry;
    use crate::error::Error;

    fn plan(entries: Vec<(&'static str, &'static str, Option<&'static str>)>) -> Plan {
        Plan {
            entries: entries
                .into_iter()
                .map(|(input, output, skip)| Entry {
                    input: PathBuf::from(input),
                    output: PathBuf::from(output),
                    skip,
                })
                .collect(),
            location: OutputLocation::BesideInputs,
        }
    }

    #[test]
    fn a_failure_does_not_stop_the_batch() {
        let plan = plan(vec![
            ("a.ass", "a_out.ass", None),
            ("b.ass", "b_out.ass", None),
            ("c.ass", "c_out.ass", None),
        ]);
        let outcome = execute(&plan, false, false, |input, _| {
            if input.ends_with("b.ass") {
                Err(Error::msg("boom"))
            } else {
                Ok(())
            }
        });
        assert_eq!(outcome.processed, 2);
        assert_eq!(outcome.failed, 1);
        assert_eq!(outcome.skipped, 0);
        assert_eq!(outcome.failures.len(), 1);
        assert!(outcome.failures[0].1.contains("boom"));
    }

    #[test]
    fn fail_fast_stops_after_the_first_failure() {
        let plan = plan(vec![
            ("a.ass", "a_out.ass", None),
            ("b.ass", "b_out.ass", None),
            ("c.ass", "c_out.ass", None),
        ]);
        let mut seen = Vec::new();
        let outcome = execute(&plan, true, false, |input, _| {
            seen.push(input.to_string_lossy().to_string());
            if input.ends_with("a.ass") {
                Err(Error::msg("boom"))
            } else {
                Ok(())
            }
        });
        assert_eq!(seen.len(), 1, "nothing runs after the first failure");
        assert_eq!(outcome.failed, 1);
        assert_eq!(outcome.processed, 0);
        assert_eq!(outcome.skipped, 2, "the remainder counts as skipped");
    }

    #[test]
    fn skipped_entries_are_counted_with_their_reason() {
        let plan = plan(vec![
            ("a.ass", "a_out.ass", Some("output exists")),
            ("b.ass", "b_out.ass", None),
        ]);
        let outcome = execute(&plan, false, false, |_, _| Ok(()));
        assert_eq!(outcome.processed, 1);
        assert_eq!(outcome.skipped, 1);
        assert_eq!(outcome.skips, vec![("output exists", 1)]);
        assert_eq!(
            counts(&outcome)["processed"]
                + counts(&outcome)["failed"]
                + counts(&outcome)["skipped"],
            2
        );
    }

    #[test]
    fn counts_sum_to_the_plan_length() {
        let plan = plan(vec![
            ("a.ass", "a_out.ass", None),
            ("b.ass", "b_out.ass", Some("output exists")),
            ("c.ass", "c_out.ass", None),
        ]);
        let outcome = execute(&plan, false, false, |input, _| {
            if input.ends_with("c.ass") {
                Err(Error::msg("boom"))
            } else {
                Ok(())
            }
        });
        assert_eq!(
            outcome.processed + outcome.failed + outcome.skipped,
            plan.entries.len()
        );
    }
}

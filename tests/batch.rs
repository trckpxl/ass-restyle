//! End-to-end tests of folder and batch input: discovery, output
//! planning, execution, reporting and exit codes.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_restyle")
}

fn base_temp() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let preferred = PathBuf::from(local).join("Temp").join("opencode");
            if preferred.is_dir() {
                return preferred;
            }
        }
    }
    std::env::temp_dir()
}

/// Creates an isolated working directory for one test.
fn workdir(tag: &str) -> PathBuf {
    let dir = base_temp().join(format!(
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

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .current_dir(dir)
        .output()
        .expect("restyle must run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn code(output: &Output) -> i32 {
    output.status.code().expect("exit code")
}

fn assert_output_policy(path: &Path) {
    let bytes = std::fs::read(path).unwrap();
    assert!(
        !bytes.starts_with(b"\xef\xbb\xbf"),
        "{}: must not start with a BOM",
        path.display()
    );
    assert!(
        !bytes.contains(&b'\r'),
        "{}: must use Unix LF only",
        path.display()
    );
    let text = String::from_utf8(bytes).unwrap_or_else(|_| {
        panic!("{}: must be UTF-8", path.display());
    });
    assert!(
        text.ends_with('\n'),
        "{}: must end with a newline",
        path.display()
    );
}

/// Copies a reference fixture to `dir/<name>` so a run has input.
fn seed(dir: &Path, name: &str) {
    std::fs::copy(fixture("vigilantes_in.ass"), dir.join(name)).unwrap();
}

/// Every file below `dir`, as slash-separated paths relative to it.
fn tree(dir: &Path) -> Vec<String> {
    let mut paths = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let entries = match std::fs::read_dir(&current) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let relative = path.strip_prefix(dir).unwrap();
                paths.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    paths.sort();
    paths
}

/// Temporary files left behind by an interrupted write.
fn leftover_temp_files(dir: &Path) -> Vec<String> {
    tree(dir)
        .into_iter()
        .filter(|path| path.ends_with(".tmp"))
        .collect()
}

// ---------------------------------------------------------------------------
// Discovery
// ---------------------------------------------------------------------------

#[test]
fn a_directory_is_processed_recursively_by_default() {
    let dir = workdir("discover-recursive");
    std::fs::create_dir_all(dir.join("subs/nested/deep")).unwrap();
    seed(&dir.join("subs"), "top.ass");
    seed(&dir.join("subs/nested"), "middle.SSA");
    seed(&dir.join("subs/nested/deep"), "bottom.ass");
    seed(&dir.join("subs/nested"), "notes.txt");

    let output = run(&dir, &["subs"]);
    assert!(output.status.success(), "{}", stderr(&output));

    let out = stdout(&output);
    assert!(out.contains("3 total, 3 processed"), "{out}");
    assert!(dir.join("subs.restyled/top.ass").exists());
    assert!(dir.join("subs.restyled/nested/middle.SSA").exists());
    assert!(dir.join("subs.restyled/nested/deep/bottom.ass").exists());
    assert!(
        !dir.join("subs.restyled/notes.txt").exists(),
        "unsupported files must not be copied"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_recursive_stops_at_the_top_level() {
    let dir = workdir("discover-shallow");
    std::fs::create_dir_all(dir.join("subs/nested")).unwrap();
    seed(&dir.join("subs"), "top.ass");
    seed(&dir.join("subs/nested"), "deep.ass");

    let output = run(&dir, &["subs", "--no-recursive"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("1 total, 1 processed"));
    assert!(dir.join("subs.restyled/top.ass").exists());
    assert!(!dir.join("subs.restyled/nested/deep.ass").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hidden_files_and_directories_are_ignored() {
    let dir = workdir("discover-hidden");
    std::fs::create_dir_all(dir.join("subs/.secret")).unwrap();
    seed(&dir.join("subs"), "visible.ass");
    seed(&dir.join("subs"), ".hidden.ass");
    seed(&dir.join("subs/.secret"), "inside.ass");

    let output = run(&dir, &["subs"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("1 total, 1 processed"));
    assert!(dir.join("subs.restyled/visible.ass").exists());
    assert!(!dir.join("subs.restyled/.hidden.ass").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn files_directories_and_mixed_arguments_are_supported() {
    let dir = workdir("discover-mixed");
    std::fs::create_dir_all(dir.join("season")).unwrap();
    seed(&dir, "loose.ass");
    seed(&dir.join("season"), "ep1.ass");
    seed(&dir.join("season"), "ep2.ssa");

    // Several inputs of both kinds in one command line.
    let output = run(&dir, &["loose.ass", "season"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("3 total, 3 processed"));
    assert!(dir.join("loose_restyled.ass").exists());
    assert!(dir.join("season.restyled/ep1.ass").exists());
    assert!(dir.join("season.restyled/ep2.ssa").exists());

    // Several plain files at once.
    let output = run(&dir, &["loose.ass", "loose.ass", "loose.ass"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("1 total"),
        "the same file must be counted once: {}",
        stdout(&output)
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn discovery_rejects_missing_and_unsupported_inputs() {
    let dir = workdir("discover-invalid");
    seed(&dir, "notes.txt");

    let output = run(&dir, &["missing.ass"]);
    assert_eq!(code(&output), 1, "a missing input must fail");
    let err = stderr(&output);
    assert!(err.contains("discovery failed"), "{err}");
    assert!(err.contains("not found"), "{err}");

    let output = run(&dir, &["notes.txt"]);
    assert_eq!(code(&output), 1, "an unsupported input must fail");
    let err = stderr(&output);
    assert!(err.contains("discovery failed"), "{err}");
    assert!(err.contains("unsupported"), "{err}");

    // Every bad argument is reported, not only the first.
    let output = run(&dir, &["missing.ass", "notes.txt"]);
    assert_eq!(code(&output), 1);
    let err = stderr(&output);
    assert!(
        err.contains("not found") && err.contains("unsupported"),
        "{err}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_empty_directory_reports_that_nothing_was_found() {
    let dir = workdir("discover-empty");
    std::fs::create_dir_all(dir.join("empty")).unwrap();

    let output = run(&dir, &["empty"]);
    assert_eq!(code(&output), 1);
    let err = stderr(&output);
    assert!(err.contains("no supported subtitle files"), "{err}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn discovery_happens_once_before_any_output_is_written() {
    let dir = workdir("discover-once");
    std::fs::create_dir_all(dir.join("subs")).unwrap();
    seed(&dir.join("subs"), "a.ass");
    seed(&dir.join("subs"), "b.ass");

    // The output directory sits inside the input tree: it would only be
    // visible to a second discovery pass, which must never happen.
    let output = run(&dir, &["subs", "-o", "subs/derived"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("2 total, 2 processed"),
        "outputs must not be rediscovered: {}",
        stdout(&output)
    );
    assert!(dir.join("subs/derived/a.ass").exists());
    assert!(dir.join("subs/derived/b.ass").exists());

    // The same run does not rewrite what it just produced.
    let after = tree(&dir.join("subs/derived"));
    assert_eq!(after, vec!["a.ass".to_string(), "b.ass".to_string()]);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn files_are_processed_in_lexicographic_order() {
    let dir = workdir("discover-order");
    std::fs::create_dir_all(dir.join("subs/sub")).unwrap();
    for name in ["subs/c.ass", "subs/a.ass", "subs/b.ass", "subs/sub/z.ass"] {
        seed(&dir, name);
    }

    let output = run(&dir, &["subs", "--verbose"]);
    assert!(output.status.success(), "{}", stderr(&output));

    let written: Vec<String> = stderr(&output)
        .lines()
        .filter_map(|line| line.strip_prefix("wrote "))
        .map(|path| {
            path.rsplit(std::path::MAIN_SEPARATOR)
                .next()
                .unwrap_or(path)
                .to_string()
        })
        .collect();
    assert_eq!(
        written,
        vec!["a.ass", "b.ass", "c.ass", "z.ass"],
        "files must be processed in path order: {written:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// Output planning
// ---------------------------------------------------------------------------

#[test]
fn a_single_file_keeps_the_sibling_restyled_default() {
    let dir = workdir("plan-single-file");
    seed(&dir, "in.ass");

    let output = run(&dir, &["in.ass"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(dir.join("in_restyled.ass").exists());
    assert_output_policy(&dir.join("in_restyled.ass"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_single_directory_gets_a_restyled_sibling_that_mirrors_it() {
    let dir = workdir("plan-single-dir");
    std::fs::create_dir_all(dir.join("subs/nested")).unwrap();
    seed(&dir.join("subs"), "a.ass");
    seed(&dir.join("subs/nested"), "b.ssa");

    let output = run(&dir, &["subs"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("output: "), "{out}");
    assert!(dir.join("subs.restyled/a.ass").exists());
    assert!(dir.join("subs.restyled/nested/b.ssa").exists());
    // The original tree is untouched.
    assert!(!dir.join("subs/a_restyled.ass").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_output_directory_keeps_relative_paths_for_one_root() {
    let dir = workdir("plan-outdir-one");
    std::fs::create_dir_all(dir.join("subs/nested")).unwrap();
    seed(&dir.join("subs"), "a.ass");
    seed(&dir.join("subs/nested"), "b.ass");

    let output = run(&dir, &["subs", "-o", "derived"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(dir.join("derived/a.ass").exists());
    assert!(
        dir.join("derived/nested/b.ass").exists(),
        "the relative structure must be mirrored"
    );
    assert!(
        !dir.join("derived/subs").exists(),
        "a single root is not prefixed"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_output_directory_prefixes_every_root_for_several_inputs() {
    let dir = workdir("plan-outdir-many");
    std::fs::create_dir_all(dir.join("s1")).unwrap();
    std::fs::create_dir_all(dir.join("s2")).unwrap();
    seed(&dir.join("s1"), "ep.ass");
    seed(&dir.join("s2"), "ep.ass");

    let output = run(&dir, &["s1", "s2", "-o", "derived"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        dir.join("derived/s1/ep.ass").exists(),
        "roots must be prefixed to avoid collisions"
    );
    assert!(dir.join("derived/s2/ep.ass").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_trailing_separator_forces_a_directory_output() {
    let dir = workdir("plan-slash");
    seed(&dir, "in.ass");

    // Without the separator this would be a file named `out`.
    let output = run(&dir, &["in.ass", "-o", "out/"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(dir.join("out/in.ass").exists());
    assert!(!dir.join("out").is_file());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn several_file_inputs_with_a_file_output_treat_it_as_a_directory() {
    let dir = workdir("plan-outfile-many");
    seed(&dir, "a.ass");
    seed(&dir, "b.ass");

    let output = run(&dir, &["a.ass", "b.ass", "-o", "named"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(dir.join("named/a.ass").exists());
    assert!(dir.join("named/b.ass").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_existing_output_is_skipped_in_batches_but_refused_for_one_file() {
    let dir = workdir("plan-existing");
    std::fs::create_dir_all(dir.join("subs")).unwrap();
    seed(&dir.join("subs"), "a.ass");
    seed(&dir.join("subs"), "b.ass");

    let output = run(&dir, &["subs"]);
    assert!(output.status.success(), "{}", stderr(&output));

    // A batch resumes: the finished files are skipped, exit stays 0.
    let output = run(&dir, &["subs"]);
    assert_eq!(code(&output), 0, "a resumable batch must succeed");
    let out = stdout(&output);
    assert!(
        out.contains("2 total, 0 processed, 0 failed, 2 skipped"),
        "{out}"
    );
    assert!(stderr(&output).contains("skipped"), "{}", stderr(&output));

    // The classic single-file invocation stays strict.
    std::fs::copy(fixture("vigilantes_in.ass"), dir.join("single.ass")).unwrap();
    let output = run(&dir, &["single.ass"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let output = run(&dir, &["single.ass"]);
    assert_eq!(code(&output), 1, "one file must still refuse to clobber");
    assert!(
        stderr(&output).contains("already exists"),
        "{}",
        stderr(&output)
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn overwrite_rewrites_existing_outputs() {
    let dir = workdir("plan-overwrite");
    std::fs::create_dir_all(dir.join("subs")).unwrap();
    seed(&dir.join("subs"), "a.ass");

    let output = run(&dir, &["subs"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let first = std::fs::read(dir.join("subs.restyled/a.ass")).unwrap();

    // Without --overwrite nothing is touched.
    let output = run(&dir, &["subs"]);
    assert_eq!(code(&output), 0);
    assert_eq!(
        std::fs::read(dir.join("subs.restyled/a.ass")).unwrap(),
        first,
        "a skipped file must stay untouched"
    );

    // --force is the same flag, spelled the old way.
    let output = run(&dir, &["subs", "--force"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("1 processed"),
        "{}",
        stdout(&output)
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn writing_over_the_input_is_refused_without_in_place() {
    let dir = workdir("plan-self");
    seed(&dir, "in.ass");

    let output = run(&dir, &["in.ass", "-o", "in.ass"]);
    assert_eq!(code(&output), 1);
    let err = stderr(&output);
    assert!(err.contains("planning failed"), "{err}");
    assert!(err.contains("refusing to overwrite"), "{err}");
    assert!(
        std::fs::read_to_string(fixture("vigilantes_in.ass")).unwrap()
            == std::fs::read_to_string(dir.join("in.ass")).unwrap(),
        "the input must be untouched"
    );

    // --in-place is the sanctioned way to do it.
    let output = run(&dir, &["in.ass", "--in-place"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_output_policy(&dir.join("in.ass"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_existing_backup_is_a_planning_error() {
    let dir = workdir("plan-backup");
    std::fs::create_dir_all(dir.join("subs")).unwrap();
    seed(&dir.join("subs"), "a.ass");
    std::fs::write(dir.join("subs/a.ass.bak"), "old").unwrap();

    let output = run(&dir, &["subs", "--backup"]);
    assert_eq!(code(&output), 1);
    let err = stderr(&output);
    assert!(err.contains("planning failed"), "{err}");
    assert!(err.contains("backup file already exists"), "{err}");
    assert!(
        !dir.join("subs.restyled").exists(),
        "nothing may be written when planning fails"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn colliding_outputs_are_detected_before_anything_is_written() {
    let dir = workdir("plan-collision");
    std::fs::create_dir_all(dir.join("one")).unwrap();
    std::fs::create_dir_all(dir.join("two")).unwrap();
    seed(&dir.join("one"), "ep.ass");
    seed(&dir.join("two"), "ep.ass");

    // Two loose files with the same name would both land on
    // `derived/ep.ass`, so the run must refuse before writing anything.
    let output = run(&dir, &["one/ep.ass", "two/ep.ass", "-o", "derived"]);
    assert_eq!(code(&output), 1);
    let err = stderr(&output);
    assert!(err.contains("planning failed"), "{err}");
    assert!(err.contains("collision"), "{err}");
    assert!(
        !dir.join("derived").exists(),
        "nothing may be written when planning fails"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// Execution and reporting
// ---------------------------------------------------------------------------

#[test]
fn batch_and_single_file_runs_produce_identical_bytes() {
    let dir = workdir("exec-equivalent");
    std::fs::create_dir_all(dir.join("subs")).unwrap();
    seed(&dir, "in.ass");
    seed(&dir.join("subs"), "in.ass");

    let single = run(&dir, &["in.ass"]);
    assert!(single.status.success(), "{}", stderr(&single));
    let batch = run(&dir, &["subs"]);
    assert!(batch.status.success(), "{}", stderr(&batch));

    let from_single = std::fs::read(dir.join("in_restyled.ass")).unwrap();
    let from_batch = std::fs::read(dir.join("subs.restyled/in.ass")).unwrap();
    assert_eq!(
        from_single, from_batch,
        "batch results must equal single-file results"
    );
    assert_output_policy(&dir.join("subs.restyled/in.ass"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_broken_file_does_not_stop_the_rest() {
    let dir = workdir("exec-failure");
    std::fs::create_dir_all(dir.join("subs")).unwrap();
    seed(&dir.join("subs"), "a.ass");
    seed(&dir.join("subs"), "b.ass");
    seed(&dir.join("subs"), "c.ass");
    std::fs::write(dir.join("subs/broken.ass"), [0xff, 0xfe, 0x41, 0x00]).unwrap();

    let output = run(&dir, &["subs"]);
    assert_eq!(code(&output), 1, "any failure must exit nonzero");
    let err = stderr(&output);
    assert!(err.contains("error: "), "{err}");
    assert!(
        err.contains("broken.ass"),
        "the failing path must be reported: {err}"
    );
    assert!(err.contains("not valid UTF-8"), "{err}");

    // The healthy files were still written.
    assert!(dir.join("subs.restyled/a.ass").exists());
    assert!(dir.join("subs.restyled/c.ass").exists());
    // The broken one produced nothing at all.
    assert!(!dir.join("subs.restyled/broken.ass").exists());
    assert!(
        leftover_temp_files(&dir.join("subs.restyled")).is_empty(),
        "no temporary files may survive a failure"
    );

    let out = stdout(&output);
    assert!(
        out.contains("4 total, 3 processed, 1 failed, 0 skipped"),
        "{out}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fail_fast_stops_after_the_first_failure() {
    let dir = workdir("exec-failfast");
    std::fs::create_dir_all(dir.join("subs")).unwrap();
    seed(&dir.join("subs"), "z1.ass");
    seed(&dir.join("subs"), "z2.ass");
    // Sorted first, so it fails before the others run.
    std::fs::write(dir.join("subs/broken.ass"), [0xff, 0xfe]).unwrap();

    let output = run(&dir, &["subs", "--fail-fast"]);
    assert_eq!(code(&output), 1);
    assert!(
        stderr(&output).contains("broken.ass"),
        "{}",
        stderr(&output)
    );
    let out = stdout(&output);
    assert!(
        out.contains("3 total, 0 processed, 1 failed, 2 skipped"),
        "{out}"
    );
    assert!(
        stderr(&output).contains("not attempted"),
        "{}",
        stderr(&output)
    );
    assert!(
        !dir.join("subs.restyled/z1.ass").exists(),
        "nothing may run after the first failure"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_summary_counts_always_add_up() {
    let dir = workdir("exec-summary");
    std::fs::create_dir_all(dir.join("subs")).unwrap();
    seed(&dir.join("subs"), "a.ass");
    seed(&dir.join("subs"), "b.ass");
    std::fs::write(dir.join("subs/broken.ass"), [0xff, 0xfe]).unwrap();

    let output = run(&dir, &["subs"]);
    assert_eq!(code(&output), 1);
    let out = stdout(&output);
    let counts: Vec<usize> = out
        .split_whitespace()
        .filter_map(|token| token.parse().ok())
        .take(4)
        .collect();
    assert_eq!(counts.len(), 4, "expected four numbers in: {out}");
    let (total, processed, failed, skipped) = (counts[0], counts[1], counts[2], counts[3]);
    assert_eq!(
        processed + failed + skipped,
        total,
        "processed + failed + skipped must equal total: {out}"
    );
    assert_eq!(total, 3);
    assert!(out.contains("output: "), "the report must say where: {out}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn quiet_suppresses_the_report_and_errors_still_show() {
    let dir = workdir("exec-quiet");
    std::fs::create_dir_all(dir.join("subs")).unwrap();
    seed(&dir.join("subs"), "a.ass");

    let output = run(&dir, &["subs", "--quiet"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).is_empty(), "{}", stdout(&output));
    assert!(stderr(&output).is_empty(), "{}", stderr(&output));

    std::fs::write(dir.join("subs/broken.ass"), [0xff, 0xfe]).unwrap();
    let output = run(&dir, &["subs", "--quiet", "--overwrite"]);
    assert_eq!(code(&output), 1);
    assert!(
        stderr(&output).contains("broken.ass"),
        "errors survive --quiet: {}",
        stderr(&output)
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn verbose_reports_every_written_file() {
    let dir = workdir("exec-verbose");
    std::fs::create_dir_all(dir.join("subs")).unwrap();
    seed(&dir.join("subs"), "a.ass");
    seed(&dir.join("subs"), "b.ass");

    let output = run(&dir, &["subs", "--verbose"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let err = stderr(&output);
    assert!(err.contains("operations:"), "{err}");
    assert_eq!(
        err.lines()
            .filter(|line| line.starts_with("wrote "))
            .count(),
        2,
        "every file must be reported: {err}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn writes_leave_no_temporary_files_behind() {
    let dir = workdir("exec-atomic");
    std::fs::create_dir_all(dir.join("subs")).unwrap();
    seed(&dir.join("subs"), "a.ass");
    seed(&dir.join("subs"), "b.ass");

    let output = run(&dir, &["subs"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        leftover_temp_files(&dir).is_empty(),
        "successful runs must not leave temporary files: {:?}",
        tree(&dir)
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn in_place_rewrites_a_whole_directory() {
    let dir = workdir("exec-inplace");
    std::fs::create_dir_all(dir.join("subs")).unwrap();
    seed(&dir.join("subs"), "a.ass");
    seed(&dir.join("subs"), "b.ass");
    let original = std::fs::read(dir.join("subs/a.ass")).unwrap();

    let output = run(&dir, &["subs", "--in-place", "--backup"]);
    assert!(output.status.success(), "{}", stderr(&output));

    for name in ["a", "b"] {
        let path = dir.join(format!("subs/{name}.ass"));
        assert_output_policy(&path);
        assert!(
            std::fs::read(&path).unwrap() != original,
            "{name} must have been rewritten"
        );
        assert!(
            dir.join(format!("subs/{name}.ass.bak")).exists(),
            "{name} must keep its backup"
        );
    }
    let out = stdout(&output);
    assert!(out.contains("in place"), "{out}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mixed_inputs_report_one_output_location_per_destination() {
    let dir = workdir("exec-locations");
    std::fs::create_dir_all(dir.join("season")).unwrap();
    seed(&dir, "loose.ass");
    seed(&dir.join("season"), "ep.ass");

    let output = run(&dir, &["loose.ass", "season"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("2 total, 2 processed"), "{out}");
    assert!(out.contains("output: "), "the report must say where: {out}");
    assert!(out.contains("season.restyled"), "{out}");

    // Both destinations hold their file.
    assert!(dir.join("loose_restyled.ass").exists());
    assert!(dir.join("season.restyled/ep.ass").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

//! End-to-end tests of the `restyle` binary: CLI behaviour, the strict
//! output policy (UTF-8, no BOM, Unix LF) and reference parity of the
//! `process` command.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_restyle")
}

/// Prefers the approved opencode temp directory, falls back to the
/// system temp directory.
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
        "restyle-cli-{tag}-{}-{}",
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

/// Runs the binary in `dir` and returns the output.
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

/// Asserts the strict output policy on a produced text file.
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
    assert!(
        !text.ends_with("\n\n"),
        "{}: must end with exactly one newline",
        path.display()
    );
}

fn style_names(text: &str) -> Vec<String> {
    let stripped = text.strip_prefix('\u{feff}').unwrap_or(text);
    let doc = restyle::ass::parse(stripped).expect("parses");
    doc.styles_section()
        .map(|section| {
            section
                .lines
                .iter()
                .filter_map(|line| match line {
                    restyle::ass::document::StyleLine::Style(style) => Some(style.name.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn events(text: &str) -> Vec<(String, String)> {
    let stripped = text.strip_prefix('\u{feff}').unwrap_or(text);
    let doc = restyle::ass::parse(stripped).expect("parses");
    doc.events()
        .iter()
        .map(|event| (event.style.clone(), event.text.clone()))
        .collect()
}

// ---------------------------------------------------------------------------
// Help / version / presets
// ---------------------------------------------------------------------------

#[test]
fn help_exits_zero_and_documents_the_commands() {
    let dir = workdir("help");
    let output = run(&dir, &["--help"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let out = stdout(&output);
    for command in ["process", "presets", "config", "info"] {
        assert!(out.contains(command), "--help must mention {command}");
    }

    // The process flags live in its own help page.
    let output = run(&dir, &["process", "--help"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let out = stdout(&output);
    for flag in [
        "--preset",
        "--unfuck",
        "--operation",
        "--in-place",
        "--backup",
        "--force",
        "--overwrite",
        "--no-recursive",
        "--fail-fast",
    ] {
        assert!(out.contains(flag), "process --help must mention {flag}");
    }
    // Batch inputs are positional and optional.
    assert!(
        out.contains("[INPUTS]..."),
        "process --help must show the input list: {out}"
    );

    // The implicit form shares the same flags.
    let output = run(&dir, &["--help"]);
    let out = stdout(&output);
    for flag in [
        "--preset",
        "--unfuck",
        "--operation",
        "--in-place",
        "--overwrite",
        "--no-recursive",
        "--fail-fast",
    ] {
        assert!(out.contains(flag), "--help must mention {flag}");
    }
    assert!(
        out.contains("[INPUTS]..."),
        "--help must show the input list: {out}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn version_exits_zero() {
    let dir = workdir("version");
    let output = run(&dir, &["--version"]);
    assert!(output.status.success());
    assert!(stdout(&output).starts_with("restyle "));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn presets_lists_the_eight_builtins() {
    let dir = workdir("presets");
    let output = run(&dir, &["presets"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let out = stdout(&output);
    for preset in [
        "gandhi",
        "cabin",
        "cabin_f",
        "lato",
        "merriweather",
        "amazon_ember",
        "ltf",
        "fira",
    ] {
        assert!(out.contains(preset), "presets must list {preset}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn presets_list_flag_shows_every_style() {
    let dir = workdir("presets-list");
    let output = run(&dir, &["presets", "--list"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let out = stdout(&output);
    // The detailed listing prints font names for every style.
    assert!(
        out.contains("Gandhi Sans"),
        "must list style details: {out}"
    );

    // --verbose renders the same detail.
    let verbose = run(&dir, &["presets", "--verbose"]);
    assert!(verbose.status.success(), "{}", stderr(&verbose));
    assert_eq!(stdout(&verbose), out, "--list and --verbose agree");

    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// The strict output policy also covers the streams themselves
// ---------------------------------------------------------------------------

/// stdout/stderr are text too: UTF-8, no BOM, no CR.
fn assert_streams_obey_policy(output: &Output) {
    for (label, bytes) in [("stdout", &output.stdout), ("stderr", &output.stderr)] {
        assert!(
            !bytes.starts_with(b"\xef\xbb\xbf"),
            "{label}: must not start with a BOM"
        );
        assert!(!bytes.contains(&b'\r'), "{label}: must be LF-only (no CR)");
        assert!(
            String::from_utf8(bytes.clone()).is_ok(),
            "{label}: must be UTF-8"
        );
    }
}

// ---------------------------------------------------------------------------
// config init / validate / path
// ---------------------------------------------------------------------------

#[test]
fn config_init_writes_valid_lf_files_and_validate_agrees() {
    let dir = workdir("config-init");

    let output = run(&dir, &["config", "init"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_output_policy(&dir.join("config/restyle.toml"));
    assert_output_policy(&dir.join("config/styles.toml"));

    // The generated files must validate.
    let output = run(&dir, &["config", "validate"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("valid"), "{}", stdout(&output));

    // config path prints both paths.
    let output = run(&dir, &["config", "path"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("restyle.toml"));
    assert!(out.contains("styles.toml"));

    // Re-running init without --force must refuse to clobber.
    let output = run(&dir, &["config", "init"]);
    assert!(!output.status.success(), "must refuse to overwrite");
    assert!(stderr(&output).contains("already exists"));

    // ...but --force must succeed.
    let output = run(&dir, &["config", "init", "--force"]);
    assert!(output.status.success(), "{}", stderr(&output));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_validate_reports_a_broken_file() {
    let dir = workdir("config-broken");
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::write(
        dir.join("config/restyle.toml"),
        "version = 1\n[process]\noperations = [\"nope\"]\n",
    )
    .unwrap();

    let output = run(&dir, &["config", "validate"]);
    assert!(!output.status.success());
    let err = stderr(&output);
    assert!(err.contains("nope"), "must report the bad operation: {err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_validate_detects_unknown_keys() {
    let dir = workdir("config-unknown");
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::write(
        dir.join("config/restyle.toml"),
        "version = 1\n[process]\npreset = \"gandhi\"\ntotally_unknown = 1\n",
    )
    .unwrap();

    let output = run(&dir, &["config", "validate"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("totally_unknown"),
        "unknown keys must be rejected: {}",
        stderr(&output)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_validate_reports_wrong_version() {
    let dir = workdir("config-version");
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::write(dir.join("config/restyle.toml"), "version = 999\n").unwrap();

    let output = run(&dir, &["config", "validate"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("version"));
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// process
// ---------------------------------------------------------------------------

#[test]
fn process_writes_restyled_output_with_reference_parity() {
    let dir = workdir("process");
    let input = dir.join("vigilantes_in.ass");
    std::fs::copy(fixture("vigilantes_in.ass"), &input).unwrap();

    let output = run(&dir, &["process", "vigilantes_in.ass"]);
    assert!(output.status.success(), "{}", stderr(&output));

    let out_path = dir.join("vigilantes_in_restyled.ass");
    assert!(out_path.exists(), "default output name must be used");
    assert_output_policy(&out_path);

    let produced = std::fs::read_to_string(&out_path).unwrap();
    let expected = std::fs::read_to_string(fixture("vigilantes_out.ass")).unwrap();

    assert_eq!(
        style_names(&produced),
        style_names(&expected),
        "style names must match the reference output"
    );
    assert_eq!(
        events(&produced),
        events(&expected),
        "events must match the reference output"
    );

    // The input must not be touched.
    let original = std::fs::read(fixture("vigilantes_in.ass")).unwrap();
    let now = std::fs::read(&input).unwrap();
    assert_eq!(original, now, "the input file must stay untouched");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn process_never_overwrites_without_force() {
    let dir = workdir("process-overwrite");
    std::fs::copy(fixture("vigilantes_in.ass"), dir.join("in.ass")).unwrap();

    let output = run(&dir, &["process", "in.ass"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let first = std::fs::read(dir.join("in_restyled.ass")).unwrap();

    // Second run must refuse because the output exists.
    let output = run(&dir, &["process", "in.ass"]);
    assert!(!output.status.success(), "must refuse to clobber output");
    assert!(
        stderr(&output).contains("already exists"),
        "{}",
        stderr(&output)
    );
    let second = std::fs::read(dir.join("in_restyled.ass")).unwrap();
    assert_eq!(first, second, "the existing output must be unchanged");

    // --force must allow the overwrite.
    let output = run(&dir, &["process", "in.ass", "--force"]);
    assert!(output.status.success(), "{}", stderr(&output));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn process_in_place_keeps_a_backup_on_request() {
    let dir = workdir("process-inplace");
    let input = dir.join("in.ass");
    std::fs::copy(fixture("lastboss_in.ass"), &input).unwrap();
    let original = std::fs::read(&input).unwrap();

    let output = run(&dir, &["process", "in.ass", "--in-place", "--backup"]);
    assert!(output.status.success(), "{}", stderr(&output));

    let backup = dir.join("in.ass.bak");
    assert!(backup.exists(), "backup must be created");
    assert_eq!(
        std::fs::read(&backup).unwrap(),
        original,
        "backup == original"
    );
    assert!(input.exists());
    assert!(
        std::fs::read(&input).unwrap() != original,
        "the input must have been rewritten"
    );
    assert_output_policy(&input);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn process_honours_output_flag_and_operation_list() {
    let dir = workdir("process-flags");
    std::fs::copy(fixture("lastboss_in.ass"), dir.join("in.ass")).unwrap();

    // Only the restyle operation (no unfuck).
    let output = run(
        &dir,
        &[
            "process",
            "in.ass",
            "-o",
            "only_restyle.ass",
            "--operation",
            "restyle",
        ],
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert_output_policy(&dir.join("only_restyle.ass"));

    // Only the unfuck operation.
    let output = run(
        &dir,
        &[
            "process",
            "in.ass",
            "-o",
            "only_unfuck.ass",
            "--operation",
            "unfuck",
        ],
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert_output_policy(&dir.join("only_unfuck.ass"));

    // The two results must differ (different operations).
    let a = std::fs::read(dir.join("only_restyle.ass")).unwrap();
    let b = std::fs::read(dir.join("only_unfuck.ass")).unwrap();
    assert_ne!(a, b, "different operations must produce different files");

    // An unknown operation is rejected.
    let output = run(
        &dir,
        &["process", "in.ass", "-o", "x.ass", "--operation", "bogus"],
    );
    assert!(!output.status.success());
    assert!(stderr(&output).contains("bogus"), "{}", stderr(&output));

    // --unfuck adds the operation to the list.
    let output = run(
        &dir,
        &[
            "process",
            "in.ass",
            "-o",
            "y.ass",
            "--operation",
            "restyle",
            "--unfuck",
        ],
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        std::fs::read(dir.join("y.ass")).unwrap() != a,
        "--unfuck must change the result"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn process_rejects_unknown_preset() {
    let dir = workdir("process-preset");
    std::fs::copy(fixture("vigilantes_in.ass"), dir.join("in.ass")).unwrap();

    let output = run(&dir, &["process", "in.ass", "--preset", "does-not-exist"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("does-not-exist"),
        "{}",
        stderr(&output)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn process_accepts_a_preset_flag_and_quiet_mode() {
    let dir = workdir("process-preset-ok");
    std::fs::copy(fixture("vigilantes_in.ass"), dir.join("in.ass")).unwrap();

    let output = run(
        &dir,
        &[
            "process", "in.ass", "--preset", "lato", "-o", "lato.ass", "-q",
        ],
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).is_empty(),
        "quiet mode must print nothing: {}",
        stdout(&output)
    );
    let text = std::fs::read_to_string(dir.join("lato.ass")).unwrap();
    assert!(text.contains("Lato"), "the lato preset must be applied");
    assert_output_policy(&dir.join("lato.ass"));

    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// implicit process: `restyle <input>` == `restyle process <input>`
// ---------------------------------------------------------------------------

#[test]
fn implicit_process_matches_explicit_process() {
    let explicit = workdir("implicit-explicit");
    let implicit = workdir("implicit-implicit");
    std::fs::copy(fixture("vigilantes_in.ass"), explicit.join("in.ass")).unwrap();
    std::fs::copy(fixture("vigilantes_in.ass"), implicit.join("in.ass")).unwrap();

    let a = run(&explicit, &["process", "in.ass"]);
    assert!(a.status.success(), "{}", stderr(&a));
    let b = run(&implicit, &["in.ass"]);
    assert!(b.status.success(), "{}", stderr(&b));
    assert_streams_obey_policy(&a);
    assert_streams_obey_policy(&b);

    let a_bytes = std::fs::read(explicit.join("in_restyled.ass")).unwrap();
    let b_bytes = std::fs::read(implicit.join("in_restyled.ass")).unwrap();
    assert_eq!(
        a_bytes, b_bytes,
        "restyle <input> must equal restyle process <input>"
    );

    let _ = std::fs::remove_dir_all(&explicit);
    let _ = std::fs::remove_dir_all(&implicit);
}

#[test]
fn implicit_process_honours_the_process_flags() {
    let dir = workdir("implicit-flags");
    std::fs::copy(fixture("lastboss_in.ass"), dir.join("in.ass")).unwrap();

    // -o and --operation work without the `process` keyword.
    let output = run(&dir, &["in.ass", "-o", "out.ass", "--operation", "restyle"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_output_policy(&dir.join("out.ass"));

    // The default output name is used when -o is omitted.
    let output = run(&dir, &["in.ass", "--operation", "restyle", "--force"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(dir.join("in_restyled.ass").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bare_invocation_reports_a_missing_input() {
    let dir = workdir("bare");
    let output = run(&dir, &[]);
    assert!(!output.status.success(), "must fail without an input");
    assert_streams_obey_policy(&output);
    let err = stderr(&output);
    assert!(
        err.contains("no input file"),
        "must say what is missing: {err}"
    );
    assert!(err.contains("error"), "must be an error: {err}");

    // Flags without an input file fail the same way.
    let output = run(&dir, &["--preset", "gandhi"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("no input file"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn input_cannot_be_combined_with_a_subcommand() {
    let dir = workdir("ambiguous");
    std::fs::copy(fixture("vigilantes_in.ass"), dir.join("in.ass")).unwrap();

    let output = run(&dir, &["in.ass", "presets"]);
    assert!(!output.status.success(), "must reject the ambiguity");
    assert_streams_obey_policy(&output);
    let err = stderr(&output);
    assert!(
        err.contains("cannot be combined"),
        "must explain the conflict: {err}"
    );
    assert!(!dir.join("in_restyled.ass").exists(), "nothing must run");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn management_commands_win_over_input_paths() {
    // Even with a file literally named `presets`, the subcommand runs.
    let dir = workdir("management-wins");
    std::fs::copy(fixture("vigilantes_in.ass"), dir.join("presets")).unwrap();

    let output = run(&dir, &["presets"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("available presets"),
        "the subcommand must win: {}",
        stdout(&output)
    );
    assert!(
        dir.join("presets").exists() && !dir.join("presets_restyled.ass").exists(),
        "the file must not be processed"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// info
// ---------------------------------------------------------------------------

#[test]
fn info_reports_file_contents() {
    let dir = workdir("info");
    std::fs::copy(fixture("vigilantes_in.ass"), dir.join("in.ass")).unwrap();

    let output = run(&dir, &["info", "in.ass"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("PlayResY"));
    assert!(out.contains("styles:"));
    assert!(out.contains("events:"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn info_fails_cleanly_on_a_missing_file() {
    let dir = workdir("info-missing");
    let output = run(&dir, &["info", "nope.ass"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("error"));
    let _ = std::fs::remove_dir_all(&dir);
}

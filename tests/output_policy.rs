//! Enforces the strict output policy on every text file this project
//! produces: UTF-8 without BOM, Unix LF line endings only, and a single
//! trailing newline.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The policy applied to one file's raw bytes.
fn assert_policy(name: &str, bytes: &[u8]) {
    assert!(
        !bytes.starts_with(b"\xef\xbb\xbf"),
        "{name}: must not start with a UTF-8 BOM"
    );
    assert!(
        !bytes.contains(&b'\r'),
        "{name}: must use Unix LF line endings only (found CR)"
    );
    let text = std::str::from_utf8(bytes)
        .unwrap_or_else(|error| panic!("{name}: must be valid UTF-8 ({error})"));
    assert!(
        !text.contains('\u{feff}'),
        "{name}: must not contain a BOM character"
    );
    assert!(text.ends_with('\n'), "{name}: must end with a newline");
    assert!(
        !text.ends_with("\n\n"),
        "{name}: must end with exactly one newline"
    );
}

fn assert_file_policy(path: &Path) {
    let bytes = std::fs::read(path).expect("file must be readable");
    assert_policy(&path.display().to_string(), &bytes);
}

// ---------------------------------------------------------------------------
// Documents and project files
// ---------------------------------------------------------------------------

#[test]
fn docs_and_project_files_obey_the_output_policy() {
    let mut checked = 0;
    let mut check = |path: PathBuf| {
        assert_file_policy(&path);
        checked += 1;
    };

    check(root().join("README.md"));
    check(root().join(".gitattributes"));
    check(root().join(".gitignore"));
    check(root().join("config/restyle.toml"));
    check(root().join("config/styles.toml"));
    for doc in [
        "docs/architecture.md",
        "docs/compatibility.md",
        "docs/configuration.md",
    ] {
        check(root().join(doc));
    }

    // Source files are text too: they must be LF-only so that a checkout
    // never rewrites them.
    for source in [
        "Cargo.toml",
        "src/lib.rs",
        "src/main.rs",
        "src/error.rs",
        "src/cli/mod.rs",
        "src/cli/commands.rs",
        "src/ass/mod.rs",
        "src/ass/parser.rs",
        "src/ass/writer.rs",
        "src/batch/mod.rs",
        "src/batch/discovery.rs",
        "src/batch/plan.rs",
        "src/batch/exec.rs",
        "src/config/loader.rs",
        "src/config/schema.rs",
        "src/config/validation.rs",
        "src/config/mod.rs",
        "src/config/inherit.rs",
        "src/operations/mod.rs",
        "src/operations/restyle.rs",
        "src/operations/unfuck.rs",
        "src/operations/cleanup.rs",
        "src/presets/mod.rs",
        "src/presets/defaults.rs",
        "tests/compat.rs",
        "tests/cli.rs",
        "tests/batch.rs",
        "tests/config.rs",
        "tests/output_policy.rs",
    ] {
        check(root().join(source));
    }

    assert!(checked >= 25, "expected many files to be checked");
}

#[test]
fn gitattributes_enforces_lf_for_everything() {
    let text = std::fs::read_to_string(root().join(".gitattributes")).unwrap();
    assert!(
        text.contains("* text=auto eol=lf"),
        ".gitattributes must force LF for all text files"
    );
}

// ---------------------------------------------------------------------------
// Generated ASS output
// ---------------------------------------------------------------------------

#[test]
fn generated_ass_files_obey_the_output_policy() {
    let fixtures = root().join("tests/fixtures");
    for name in [
        "vigilantes_in.ass",
        "vigilantes_out.ass",
        "lastboss_in.ass",
        "lastboss_out.ass",
    ] {
        let text = std::fs::read_to_string(fixtures.join(name)).unwrap();
        let stripped = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let doc = restyle::ass::parse(stripped).expect("fixture parses");
        let written = restyle::ass::writer::to_string(&doc);
        assert_policy(&format!("generated {name}"), written.as_bytes());
    }
}

// ---------------------------------------------------------------------------
// Generated configuration files
// ---------------------------------------------------------------------------

#[test]
fn generated_config_files_obey_the_output_policy() {
    assert_policy(
        "generated restyle.toml",
        restyle::config::loader::default_restyle_toml().as_bytes(),
    );
    assert_policy(
        "generated styles.toml",
        restyle::config::loader::default_styles_toml().as_bytes(),
    );
}

#[test]
fn generated_configs_roundtrip_into_the_defaults() {
    let restyle = restyle::config::loader::parse_restyle(
        &restyle::config::loader::default_restyle_toml(),
        None,
    )
    .expect("generated restyle.toml parses");
    assert_eq!(
        restyle,
        restyle::config::schema::RestyleConfig::default(),
        "generated restyle.toml must express the built-in defaults"
    );

    let styles = restyle::config::loader::parse_styles(
        &restyle::config::loader::default_styles_toml(),
        None,
    )
    .expect("generated styles.toml parses");
    assert_eq!(
        styles.presets.0.len(),
        8,
        "all built-in presets are written out"
    );

    // The generated presets must be identical to the built-ins.
    let effective =
        restyle::config::loader::effective_presets(&styles).expect("generated presets resolve");
    for (configured, builtin) in effective
        .iter()
        .zip(restyle::presets::defaults::builtin_presets())
    {
        assert_eq!(configured.name, builtin.name);
        assert_eq!(configured.styles, builtin.styles);
    }
}

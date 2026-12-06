//! Implementation of the CLI commands.

use super::ProcessArgs;
use crate::ass::document::{SectionKind, StyleLine};
use crate::config::loader::{self, ConfigPaths, ConfigSource, LoadedConfig};
use crate::config::validation::{self, KNOWN_OPERATIONS};
use crate::error::{Error, Result};
use crate::operations::{cleanup, restyle, unfuck};
use std::path::{Path, PathBuf};

/// Prints an error and returns the exit code.
fn fail(error: Error) -> i32 {
    eprintln!("error: {error}");
    1
}

/// Runs `process` (the implicit `restyle <input>` form resolves here too).
pub fn process(input: PathBuf, args: ProcessArgs) -> i32 {
    match process_inner(&input, &args) {
        Ok(()) => 0,
        Err(error) => fail(error),
    }
}

fn process_inner(input: &Path, args: &ProcessArgs) -> Result<()> {
    let loaded = loader::load(args.config.as_deref(), args.styles.as_deref())?;
    let presets = loader::effective_presets(&loaded.styles)?;
    let preset_name = args
        .preset
        .as_deref()
        .unwrap_or(&loaded.restyle.process.preset);
    let preset =
        loader::find_preset(&presets, preset_name).ok_or_else(|| Error::MissingPreset {
            name: preset_name.to_string(),
        })?;

    let operations = resolve_operations(args, &loaded)?;
    if args.verbose && !args.quiet {
        eprintln!(
            "config: {} / {}",
            loaded.restyle_source.describe(),
            loaded.styles_source.describe()
        );
        eprintln!("operations: {}", operations.join(", "));
    }

    let text = read_utf8(input)?;
    let mut doc = crate::ass::parse(&text)?;

    for operation in &operations {
        match operation.as_str() {
            "unfuck" => {
                if !loaded.restyle.unfuck.enabled {
                    if args.verbose && !args.quiet {
                        eprintln!("unfuck: disabled in the configuration, skipped");
                    }
                } else {
                    let stats =
                        unfuck::apply(&mut doc, &loaded.restyle.general, &loaded.restyle.unfuck);
                    if args.verbose && !args.quiet {
                        eprintln!(
                            "unfuck: {} lines restyled ({} tagged, {} replaced)",
                            stats.restyled, stats.tagged, stats.replaced
                        );
                    }
                }
            }
            "restyle" => {
                let options = restyle::RestyleOptions {
                    clean_after: loaded.restyle.restyle.clean_after,
                    delete_existing: loaded.restyle.restyle.delete_existing,
                    adjust_styles: loaded.restyle.restyle.adjust_styles,
                };
                let stats = restyle::apply(&mut doc, preset.styles.clone(), &options)?;
                if args.verbose && !args.quiet {
                    let resized = if stats.resized {
                        format!("resized for PlayResY {}", stats.play_res_y)
                    } else {
                        "not resized".to_string()
                    };
                    eprintln!(
                        "restyle: {} -> {} styles ({resized})",
                        stats.styles_before, stats.styles_after
                    );
                }
            }
            "clean" => {
                let stats = cleanup::clean_styles(&mut doc);
                if args.verbose && !args.quiet {
                    eprintln!("clean: removed {} unused styles", stats.removed);
                }
            }
            other => {
                return Err(Error::UnknownOperation {
                    name: other.to_string(),
                });
            }
        }
    }

    let output = resolve_output(input, args)?;
    guard_overwrite(input, args, &output)?;

    if args.backup {
        let backup_path = backup_path(input);
        if backup_path.exists() && !args.force {
            return Err(Error::msg(format!(
                "backup file already exists: {} (use --force to overwrite)",
                backup_path.display()
            )));
        }
        std::fs::copy(input, &backup_path).map_err(|source| Error::Write {
            path: backup_path.clone(),
            source,
        })?;
        if !args.quiet {
            eprintln!("backup: {}", backup_path.display());
        }
    }

    if let Some(parent) = output.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|source| Error::Write {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    crate::ass::writer::write_file(&doc, &output)?;

    if !args.quiet {
        let stats = doc.stats();
        println!(
            "wrote {} ({} styles, {} events) using preset '{}'",
            output.display(),
            stats.styles,
            stats.events,
            preset.name
        );
    }
    Ok(())
}

/// Resolves and validates the operation list.
fn resolve_operations(args: &ProcessArgs, loaded: &LoadedConfig) -> Result<Vec<String>> {
    let mut operations: Vec<String> = match &args.operation {
        Some(list) => list.iter().map(|op| op.to_lowercase()).collect(),
        None => loaded.restyle.process.operations.clone(),
    };
    if args.unfuck && !operations.iter().any(|op| op == "unfuck") {
        operations.insert(0, "unfuck".to_string());
    }
    for operation in &operations {
        if !KNOWN_OPERATIONS.contains(&operation.as_str()) {
            return Err(Error::UnknownOperation {
                name: operation.clone(),
            });
        }
    }
    Ok(operations)
}

/// The output path when neither `-o` nor `--in-place` is given.
fn default_output(input: &Path) -> PathBuf {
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

fn resolve_output(input: &Path, args: &ProcessArgs) -> Result<PathBuf> {
    if args.in_place {
        return Ok(input.to_path_buf());
    }
    if let Some(output) = &args.output {
        return Ok(output.clone());
    }
    Ok(default_output(input))
}

/// Refuses to clobber files unexpectedly.
fn guard_overwrite(input: &Path, args: &ProcessArgs, output: &Path) -> Result<()> {
    if output == input && !args.in_place && !args.force {
        return Err(Error::msg(format!(
            "refusing to overwrite the input file '{}' (use --in-place or --force)",
            input.display()
        )));
    }
    if output.exists() && output != input && !args.force {
        return Err(Error::msg(format!(
            "output file already exists: {} (use --force to overwrite)",
            output.display()
        )));
    }
    Ok(())
}

fn backup_path(input: &Path) -> PathBuf {
    let mut name = input.as_os_str().to_os_string();
    name.push(".bak");
    PathBuf::from(name)
}

/// Reads a file as UTF-8 (a BOM is tolerated on input).
fn read_utf8(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })?;
    String::from_utf8(bytes).map_err(|_| Error::NotUtf8 {
        path: path.to_path_buf(),
        detail: "the file is not valid UTF-8".to_string(),
    })
}

/// Runs `presets`.
pub fn presets(config: Option<PathBuf>, styles: Option<PathBuf>, verbose: bool) -> i32 {
    match presets_inner(config, styles, verbose) {
        Ok(()) => 0,
        Err(error) => fail(error),
    }
}

fn presets_inner(config: Option<PathBuf>, styles: Option<PathBuf>, verbose: bool) -> Result<()> {
    let loaded = loader::load(config.as_deref(), styles.as_deref())?;
    let presets = loader::effective_presets(&loaded.styles)?;

    match (&loaded.restyle_source, &loaded.styles_source) {
        (ConfigSource::File(path), _) | (_, ConfigSource::File(path)) => {
            eprintln!("configuration: {}", path.display());
        }
        _ => eprintln!("configuration: built-in defaults"),
    }

    println!("available presets ({}):", presets.len());
    for preset in &presets {
        println!("  {:<14} {}", preset.name, preset.description);
        if verbose {
            for style in &preset.styles {
                println!(
                    "      {:<12} {} {} outline {} shadow {} margins {}/{}/{}",
                    style.name,
                    style.fontname,
                    crate::ass::fmt::fmt_g(style.fontsize),
                    crate::ass::fmt::fmt_g(style.outline),
                    crate::ass::fmt::fmt_g(style.shadow),
                    style.margin_l,
                    style.margin_r,
                    style.margin_v
                );
            }
        }
    }
    Ok(())
}

/// Runs `config init|validate|path`.
pub fn config_init(config: Option<PathBuf>, styles: Option<PathBuf>, force: bool) -> i32 {
    match config_init_inner(config, styles, force) {
        Ok(()) => 0,
        Err(error) => fail(error),
    }
}

fn config_init_inner(config: Option<PathBuf>, styles: Option<PathBuf>, force: bool) -> Result<()> {
    let paths = resolve_paths(config, styles);
    for (path, contents) in [
        (&paths.restyle, loader::default_restyle_toml()),
        (&paths.styles, loader::default_styles_toml()),
    ] {
        if path.exists() && !force {
            return Err(Error::msg(format!(
                "{} already exists (use --force to overwrite)",
                path.display()
            )));
        }
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|source| Error::Write {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        std::fs::write(path, contents).map_err(|source| Error::Write {
            path: path.clone(),
            source,
        })?;
        println!("wrote {}", path.display());
    }
    Ok(())
}

pub fn config_validate(config: Option<PathBuf>, styles: Option<PathBuf>) -> i32 {
    let paths = resolve_paths(config, styles);
    let restyle_required = paths.restyle_explicit;
    let styles_required = paths.styles_explicit;
    let issues = validation::validate_files(
        &paths.restyle,
        restyle_required,
        &paths.styles,
        styles_required,
    );

    if issues.is_empty() {
        let restyle_exists = paths.restyle.exists();
        let styles_exists = paths.styles.exists();
        if !restyle_exists && !styles_exists {
            println!(
                "no configuration files found; the built-in defaults are in use (run 'restyle config init' to create {})",
                paths.dir().display()
            );
        } else {
            println!("configuration is valid");
            println!("  restyle: {}", paths.restyle.display());
            println!("  styles:  {}", paths.styles.display());
        }
        0
    } else {
        eprintln!("configuration is invalid:");
        for issue in &issues {
            eprintln!("  - {issue}");
        }
        1
    }
}

pub fn config_path(config: Option<PathBuf>, styles: Option<PathBuf>) -> i32 {
    let paths = resolve_paths(config, styles);
    println!("directory: {}", paths.dir().display());
    for (label, path) in [("restyle", &paths.restyle), ("styles", &paths.styles)] {
        let state = if path.exists() { "exists" } else { "missing" };
        println!("{label}: {} ({state})", path.display());
    }
    0
}

/// Runs `info`.
pub fn info(input: PathBuf, config: Option<PathBuf>, styles: Option<PathBuf>) -> i32 {
    match info_inner(input, config, styles) {
        Ok(()) => 0,
        Err(error) => fail(error),
    }
}

fn info_inner(input: PathBuf, config: Option<PathBuf>, styles: Option<PathBuf>) -> Result<()> {
    let text = read_utf8(&input)?;
    let doc = crate::ass::parse(&text)?;
    let stats = doc.stats();

    let loaded = loader::load(config.as_deref(), styles.as_deref())?;

    println!("file: {}", input.display());
    match doc.info_value("PlayResX") {
        Some(value) => println!("PlayResX: {value}"),
        None => println!("PlayResX: (not set)"),
    }
    println!("PlayResY: {}", doc.play_res_y());
    println!(
        "sections: {} | styles: {} | events: {} ({} dialogue, {} comment, {} other)",
        stats.sections,
        stats.styles,
        stats.events,
        stats.dialogues,
        stats.comments,
        stats.other_events
    );
    println!(
        "preset: {} ({})",
        loaded.restyle.process.preset,
        if loaded.restyle_source == ConfigSource::BuiltIn {
            "built-in defaults".to_string()
        } else {
            loaded.restyle_source.describe()
        }
    );

    if let Some(section) = doc.styles_section() {
        println!("styles:");
        for line in section.lines {
            if let StyleLine::Style(style) = line {
                println!(
                    "  {:<16} {} {} outline {} shadow {} margins {}/{}/{}",
                    style.name,
                    style.fontname,
                    crate::ass::fmt::fmt_g(style.fontsize),
                    crate::ass::fmt::fmt_g(style.outline),
                    crate::ass::fmt::fmt_g(style.shadow),
                    style.margin_l,
                    style.margin_r,
                    style.margin_v
                );
            }
        }
    }

    for section in &doc.sections {
        if let SectionKind::Lines { lines } = &section.kind
            && !lines.is_empty()
        {
            println!(
                "section [{}]: {} preserved lines",
                section.name,
                lines.len()
            );
        }
    }

    Ok(())
}

/// Resolves the configuration paths, tracking whether they were given
/// explicitly (explicit paths must exist).
#[derive(Debug)]
struct ResolvedPaths {
    restyle: PathBuf,
    styles: PathBuf,
    restyle_explicit: bool,
    styles_explicit: bool,
}

impl ResolvedPaths {
    fn dir(&self) -> &Path {
        self.restyle.parent().unwrap_or(Path::new("config"))
    }
}

fn resolve_paths(config: Option<PathBuf>, styles: Option<PathBuf>) -> ResolvedPaths {
    let defaults: ConfigPaths = loader::default_paths();
    ResolvedPaths {
        restyle_explicit: config.is_some(),
        styles_explicit: styles.is_some(),
        restyle: config.unwrap_or(defaults.restyle),
        styles: styles.unwrap_or(defaults.styles),
    }
}

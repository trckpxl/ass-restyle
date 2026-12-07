//! Command line interface.

pub mod commands;

use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

/// restyle: standalone subtitle restyling tool.
#[derive(Debug, Parser)]
#[command(
    name = "restyle",
    version,
    about = "Restyle ASS/SSA subtitle files with configurable style presets",
    long_about = "Restyle ASS/SSA subtitle files with configurable style presets.\n\n\
        It ports the styling functionality of the Python library muxtools\n\
        (restyle, unfuck, clean_styles, resizing) to a standalone,\n\
        cross-platform binary. All rules and presets live in\n\
        config/restyle.toml and config/styles.toml.\n\n\
        Input may be a file, a directory, or several of either:\n\
        `restyle input.ass` and `restyle process input.ass` are the\n\
        same, and `restyle ./subs/` restyles every subtitle file in\n\
        the folder."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Input files and/or directories (.ass / .ssa) — shorthand for `process`.
    #[arg(num_args = 0..)]
    pub inputs: Vec<PathBuf>,

    #[command(flatten)]
    pub process: ProcessArgs,
}

/// Arguments shared by the implicit form (`restyle <inputs>`) and the
/// explicit `process` subcommand.
#[derive(Debug, Args)]
pub struct ProcessArgs {
    /// Output file or directory (default: next to the input).
    #[arg(short = 'o', long)]
    pub output: Option<PathBuf>,

    /// Style preset to use (default: preset from the configuration).
    #[arg(long)]
    pub preset: Option<String>,

    /// Run the unfuck operation even when --operation says otherwise.
    #[arg(long)]
    pub unfuck: bool,

    /// Operations to run, in order: unfuck, restyle, clean.
    #[arg(long, value_delimiter = ',')]
    pub operation: Option<Vec<String>>,

    /// Path to restyle.toml.
    #[arg(long)]
    pub config: Option<PathBuf>,

    /// Path to styles.toml.
    #[arg(long)]
    pub styles: Option<PathBuf>,

    /// Overwrite the input files instead of writing new ones.
    #[arg(long, conflicts_with = "output")]
    pub in_place: bool,

    /// Keep a backup of every input file before writing.
    #[arg(long)]
    pub backup: bool,

    /// Replace existing output (and backup) files.
    #[arg(long = "overwrite", visible_alias = "force")]
    pub overwrite: bool,

    /// Do not descend into subdirectories.
    #[arg(long)]
    pub no_recursive: bool,

    /// Stop after the first failing file.
    #[arg(long)]
    pub fail_fast: bool,

    /// Suppress all output except errors.
    #[arg(short = 'q', long, conflicts_with = "verbose")]
    pub quiet: bool,

    /// Print detailed progress information.
    #[arg(short = 'v', long)]
    pub verbose: bool,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Process subtitle files and/or directories.
    Process {
        /// Input files and directories (.ass / .ssa).
        #[arg(num_args = 0..)]
        inputs: Vec<PathBuf>,

        #[command(flatten)]
        process: ProcessArgs,
    },

    /// List the available style presets.
    Presets {
        /// Path to restyle.toml.
        #[arg(long)]
        config: Option<PathBuf>,
        /// Path to styles.toml.
        #[arg(long)]
        styles: Option<PathBuf>,
        /// Show every style of every preset.
        #[arg(short = 'v', long)]
        verbose: bool,
        /// Show every style of every preset (same as --verbose).
        #[arg(long)]
        list: bool,
    },

    /// Manage the configuration files.
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },

    /// Show information about a subtitle file.
    Info {
        /// Input subtitle file.
        input: PathBuf,
        /// Path to restyle.toml.
        #[arg(long)]
        config: Option<PathBuf>,
        /// Path to styles.toml.
        #[arg(long)]
        styles: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
pub enum ConfigAction {
    /// Write the default configuration files.
    Init {
        /// Path to restyle.toml.
        #[arg(long)]
        config: Option<PathBuf>,
        /// Path to styles.toml.
        #[arg(long)]
        styles: Option<PathBuf>,
        /// Overwrite existing configuration files.
        #[arg(long)]
        force: bool,
    },
    /// Validate the configuration files.
    Validate {
        /// Path to restyle.toml.
        #[arg(long)]
        config: Option<PathBuf>,
        /// Path to styles.toml.
        #[arg(long)]
        styles: Option<PathBuf>,
    },
    /// Print the configuration file paths.
    Path {
        /// Path to restyle.toml.
        #[arg(long)]
        config: Option<PathBuf>,
        /// Path to styles.toml.
        #[arg(long)]
        styles: Option<PathBuf>,
    },
}

/// The management subcommands, which must never be mistaken for input.
const SUBCOMMANDS: [&str; 5] = ["process", "presets", "config", "info", "help"];

/// Parses the command line and runs the requested command, returning the
/// process exit code.
pub fn run() -> i32 {
    let cli = Cli::parse();

    // A management subcommand and input paths at once is ambiguous.
    if let Some(command) = cli.command {
        if let Some(input) = cli.inputs.first() {
            eprintln!(
                "error: input path '{}' cannot be combined with the '{}' subcommand",
                input.display(),
                subcommand_name(&command)
            );
            eprintln!("Try 'restyle --help' for usage.");
            return 1;
        }
        return run_command(command);
    }

    // The positional list is greedy, so a subcommand name that follows
    // an input path would otherwise be treated as a path.
    if let Some(input) = cli.inputs.iter().find(|input| {
        input
            .to_str()
            .is_some_and(|text| SUBCOMMANDS.contains(&text))
    }) {
        let name = input.to_str().unwrap_or_default();
        eprintln!(
            "error: input path '{}' cannot be combined with the '{}' subcommand",
            input.display(),
            name
        );
        eprintln!("Try 'restyle --help' for usage.");
        return 1;
    }

    if cli.inputs.is_empty() {
        eprintln!("error: no input file or directory given");
        eprintln!(
            "usage: restyle <input.ass|directory> [options]  (or 'restyle process <input.ass|directory>')"
        );
        eprintln!("Try 'restyle --help' for usage.");
        return 1;
    }
    commands::process(cli.inputs, cli.process)
}

/// Runs an explicitly requested subcommand.
fn run_command(command: Command) -> i32 {
    match command {
        Command::Process { inputs, process } => commands::process(inputs, process),
        Command::Presets {
            config,
            styles,
            verbose,
            list,
        } => commands::presets(config, styles, verbose || list),
        Command::Config { action } => match action {
            ConfigAction::Init {
                config,
                styles,
                force,
            } => commands::config_init(config, styles, force),
            ConfigAction::Validate { config, styles } => commands::config_validate(config, styles),
            ConfigAction::Path { config, styles } => commands::config_path(config, styles),
        },
        Command::Info {
            input,
            config,
            styles,
        } => commands::info(input, config, styles),
    }
}

/// The name of a subcommand, for error messages.
fn subcommand_name(command: &Command) -> &'static str {
    match command {
        Command::Process { .. } => "process",
        Command::Presets { .. } => "presets",
        Command::Config { .. } => "config",
        Command::Info { .. } => "info",
    }
}

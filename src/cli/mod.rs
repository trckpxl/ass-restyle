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
        An input file given without a subcommand is processed directly:\n\
        `restyle input.ass` is the same as `restyle process input.ass`."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Input subtitle file (.ass / .ssa) — shorthand for `process`.
    pub input: Option<PathBuf>,

    #[command(flatten)]
    pub process: ProcessArgs,
}

/// Arguments shared by the implicit form (`restyle <input>`) and the
/// explicit `process` subcommand.
#[derive(Debug, Args)]
pub struct ProcessArgs {
    /// Output file (default: <input>_restyled.ass).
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

    /// Overwrite the input file instead of writing a new one.
    #[arg(long, conflicts_with = "output")]
    pub in_place: bool,

    /// Keep a backup of the input file before writing.
    #[arg(long)]
    pub backup: bool,

    /// Overwrite existing output (and backup) files.
    #[arg(long)]
    pub force: bool,

    /// Suppress all output except errors.
    #[arg(short = 'q', long, conflicts_with = "verbose")]
    pub quiet: bool,

    /// Print detailed progress information.
    #[arg(short = 'v', long)]
    pub verbose: bool,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Process a subtitle file.
    Process {
        /// Input subtitle file (.ass / .ssa).
        input: PathBuf,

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

/// Parses the command line and runs the requested command, returning the
/// process exit code.
pub fn run() -> i32 {
    let cli = Cli::parse();

    // A management subcommand and an input file at once is ambiguous.
    if let Some(command) = cli.command {
        if let Some(input) = cli.input {
            eprintln!(
                "error: input file '{}' cannot be combined with the '{}' subcommand",
                input.display(),
                subcommand_name(&command)
            );
            eprintln!("Try 'restyle --help' for usage.");
            return 1;
        }
        return run_command(command);
    }

    match cli.input {
        Some(input) => commands::process(input, cli.process),
        None => {
            eprintln!("error: no input file given");
            eprintln!("usage: restyle <input.ass> [options]  (or 'restyle process <input.ass>')");
            eprintln!("Try 'restyle --help' for usage.");
            1
        }
    }
}

/// Runs an explicitly requested subcommand.
fn run_command(command: Command) -> i32 {
    match command {
        Command::Process { input, process } => commands::process(input, process),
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

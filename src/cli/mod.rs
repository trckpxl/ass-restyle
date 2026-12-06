//! Command line interface.

pub mod commands;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// restyle: standalone subtitle restyling tool.
#[derive(Debug, Parser)]
#[command(
    name = "restyle",
    version,
    about = "Restyle ASS/SSA subtitle files with configurable style presets",
    long_about = "Restyle ASS/SSA subtitle files with configurable style presets.\n\n\
        It ports the styling functionality of the Python library muxtools\n\
        (restyle, unfuck_cr, clean_styles, resizing) to a standalone,\n\
        cross-platform binary. All rules and presets live in\n\
        config/restyle.toml and config/styles.toml."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Process a subtitle file.
    Process {
        /// Input subtitle file (.ass / .ssa).
        input: PathBuf,

        /// Output file (default: <input>_restyled.ass).
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,

        /// Style preset to use (default: preset from the configuration).
        #[arg(long)]
        preset: Option<String>,

        /// Run the unfuck-cr operation even when --operation says otherwise.
        #[arg(long)]
        unfuck_cr: bool,

        /// Operations to run, in order: unfuck-cr, restyle, clean.
        #[arg(long, value_delimiter = ',')]
        operation: Option<Vec<String>>,

        /// Path to restyle.toml.
        #[arg(long)]
        config: Option<PathBuf>,

        /// Path to styles.toml.
        #[arg(long)]
        styles: Option<PathBuf>,

        /// Overwrite the input file instead of writing a new one.
        #[arg(long, conflicts_with = "output")]
        in_place: bool,

        /// Keep a backup of the input file before writing.
        #[arg(long)]
        backup: bool,

        /// Overwrite existing output (and backup) files.
        #[arg(long)]
        force: bool,

        /// Suppress all output except errors.
        #[arg(short = 'q', long, conflicts_with = "verbose")]
        quiet: bool,

        /// Print detailed progress information.
        #[arg(short = 'v', long)]
        verbose: bool,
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
    match cli.command {
        Command::Process {
            input,
            output,
            preset,
            unfuck_cr,
            operation,
            config,
            styles,
            in_place,
            backup,
            force,
            quiet,
            verbose,
        } => commands::process(commands::ProcessArgs {
            input,
            output,
            preset,
            unfuck_cr,
            operation,
            config,
            styles,
            in_place,
            backup,
            force,
            quiet,
            verbose,
        }),
        Command::Presets {
            config,
            styles,
            verbose,
        } => commands::presets(config, styles, verbose),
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

//! Command-line client for the ora scheduler.
//!
//! The commands are also exposed as a library so that other command-line tools can embed them
//! with their own [`AdminClient`], e.g. one that authenticates its requests.
//!
//! ```ignore
//! #[derive(clap::Parser)]
//! struct Cli {
//!     #[arg(long, short = 'o', default_value = "table")]
//!     output: ora_cli::OutputFormat,
//!     #[command(subcommand)]
//!     command: Option<ora_cli::Command>,
//! }
//!
//! let cli = Cli::parse();
//! cli.command.unwrap_or_default().execute(client, cli.output).await?;
//! ```

use clap::{ArgMatches, FromArgMatches, Subcommand};
use ora::AdminClient;

#[doc(hidden)]
pub use commands::Cli;
pub use output::OutputFormat;

mod commands;
mod completions;
mod output;
mod tui;

/// Set the function that creates the client used by dynamic shell completions,
/// e.g. one that authenticates its requests.
///
/// Without it, completions connect to the server given by `--url` or `ORA_URL`.
///
/// The function is called within a tokio runtime, returning `None` disables
/// the completions that need the server.
/// It must be set before [`clap_complete::CompleteEnv::complete`] is called,
/// only the first call has an effect.
pub fn set_completion_client(create_client: fn() -> Option<AdminClient>) {
    _ = completions::COMPLETION_CLIENT.set(create_client);
}

/// The subcommands of the ora command-line client.
///
/// The default command starts the TUI.
#[derive(Default)]
pub struct Command(commands::Command);

impl Command {
    /// Execute the command with the given client.
    ///
    /// The output format is used by the list commands.
    pub async fn execute(self, client: AdminClient, output: OutputFormat) -> eyre::Result<()> {
        self.0.execute(client, output).await
    }
}

impl FromArgMatches for Command {
    fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
        commands::Command::from_arg_matches(matches).map(Self)
    }

    fn update_from_arg_matches(&mut self, matches: &ArgMatches) -> Result<(), clap::Error> {
        self.0.update_from_arg_matches(matches)
    }
}

impl Subcommand for Command {
    fn augment_subcommands(cmd: clap::Command) -> clap::Command {
        commands::Command::augment_subcommands(cmd)
    }

    fn augment_subcommands_for_update(cmd: clap::Command) -> clap::Command {
        commands::Command::augment_subcommands_for_update(cmd)
    }

    fn has_subcommand(name: &str) -> bool {
        commands::Command::has_subcommand(name)
    }
}

mod help;
mod pack;
mod unpack;

use anyhow::Result;
use clap::{ArgAction, CommandFactory, Parser, Subcommand};

use self::{pack::PackArgs, unpack::UnpackArgs};

#[derive(Debug, Parser)]
#[command(
    name = "phex",
    about = help::about(),
    styles = help::styles(),
)]
struct Cli {
    #[arg(short = 'v', long = "version", help="Print version and exit", action = ArgAction::Count, global = true)]
    version: u8,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Build a Phaser 3 sprite atlas from images
    Pack(PackArgs),
    /// Extract frames from a Phaser atlas
    Unpack(UnpackArgs),
}

impl Cli {
    fn run(self) -> Result<()> {
        if self.version > 0 {
            print_version(self.version);
            return Ok(());
        }

        match self.command {
            Some(Command::Pack(args)) => pack::run(args),
            Some(Command::Unpack(args)) => unpack::run(args),
            None => {
                Self::command().print_help()?;
                println!();
                Ok(())
            }
        }
    }
}

pub(crate) fn run() -> Result<()> {
    Cli::parse().run()
}

fn print_version(verbosity: u8) {
    let version = env!("CARGO_PKG_VERSION");
    match verbosity {
        1 => print!("{version}"),
        2 => print!("{version}-{}", std::env::consts::OS),
        _ => print!(
            "{version}-{}-{}",
            std::env::consts::OS,
            std::env::consts::ARCH,
        ),
    };
}

mod cli;
mod imageutil;
mod output;
mod pack;
mod path;
mod phaser;
mod progress;
mod unpack;

fn main() {
    if let Err(error) = cli::run() {
        eprintln!("error: {error:#}");
        std::process::exit(1);
    }
}

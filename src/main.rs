use clap::Parser;

mod snapshot;
mod time;

#[derive(Debug, Parser)]
#[command(version, about = "A local backup engine for linux")]
enum Commands {
    New,
}

fn main() {
    let commands = Commands::parse();
}

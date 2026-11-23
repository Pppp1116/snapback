use clap::Parser;

mod file_processer;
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

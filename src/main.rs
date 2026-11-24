#![feature(specialization)]
#![feature(str_as_str)]
#![feature(negative_impls, auto_traits, with_negative_coherence)]
#![allow(incomplete_features)]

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

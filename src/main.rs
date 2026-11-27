#![feature(specialization)]
#![feature(str_as_str)]
#![feature(negative_impls, auto_traits, with_negative_coherence)]
#![allow(incomplete_features)]
#![feature(random)]

use clap::Parser;

mod decoding;
mod error;
mod file_processer;
mod footer;
mod io_operations;
mod time;

#[derive(Debug, Parser)]
#[command(version, about = "A local backup engine for linux")]
enum Commands {
    New,
}

fn main() {
    let _commands = Commands::parse();
}

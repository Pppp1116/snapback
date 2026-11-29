#![feature(specialization)]
#![feature(str_as_str, error_generic_member_access)]
#![feature(negative_impls, auto_traits, with_negative_coherence)]
#![allow(incomplete_features)]
#![feature(random)]

use clap::Parser;
use small_helpers::error::Result;

use crate::small_helpers::config::Config;

mod io;
mod items;
mod small_helpers;

#[derive(Debug, Parser)]
#[command(version, about = "A local backup engine for linux")]
enum Commands {
    New,
    SetBackup,
}

fn main() -> Result<()> {
    let commands = Commands::parse();
    let config = Config::open()?;

    Ok(())
}

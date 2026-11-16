mod network;
mod types;

#[cfg(all(feature = "dhcp", feature = "arp"))]
compile_error!("feature \"dhcp\" and feature \"arp\" cannot be enabled at the same time");

#[cfg(feature = "dhcp")]
mod dhcp;

#[cfg(feature = "arp")]
mod arp;

extern crate log;

use crate::network::monitor_network;
use clap::Parser;
use log::LevelFilter;
use std::process;
use syslog::{BasicLogger, Facility, Formatter3164};

fn init_logger(level: LevelFilter) {
    let formatter = Formatter3164 {
        facility: Facility::LOG_USER,
        hostname: None,
        process: clap::crate_name!().into(),
        pid: 0,
    };

    let logger = match syslog::unix(formatter) {
        Err(e) => {
            println!("impossible to connect to syslog: {:?}", e);
            return;
        }
        Ok(logger) => logger,
    };
    log::set_boxed_logger(Box::new(BasicLogger::new(logger)))
        .map(|()| log::set_max_level(level))
        .expect("Syslog setup failed for unknown reason!");
}

#[derive(clap::Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    #[arg(short, long)]
    verbose: bool,

    network_interface: String,
}

fn main() {
    let cli = Cli::parse();

    let loglevel: LevelFilter = if cli.verbose {
        LevelFilter::Debug
    } else {
        LevelFilter::Info
    };
    init_logger(loglevel);

    if let Err(error) = monitor_network(&cli.network_interface) {
        eprintln!("{} failed: {}", clap::crate_name!(), error);
        process::exit(1);
    }
}

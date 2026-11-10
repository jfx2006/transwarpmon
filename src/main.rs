mod network;
mod types;

#[cfg(all(feature = "dhcp", feature = "arp"))]
compile_error!("feature \"dhcp\" and feature \"arp\" cannot be enabled at the same time");

#[cfg(feature = "dhcp")]
mod dhcp;

#[cfg(feature = "arp")]
mod arp;

use crate::network::monitor_network;
use clap::Parser;
use log::{LevelFilter, Log, Metadata, Record};
use std::io::{self, Write};
use std::process;
use std::sync::OnceLock;

struct StderrLogger;

static LOGGER: OnceLock<StderrLogger> = OnceLock::new();

impl Log for StderrLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &Record<'_>) {
        if self.enabled(record.metadata()) {
            let mut stderr = io::stderr().lock();
            let _ = writeln!(stderr, "[{}] {}", record.level(), record.args());
        }
    }

    fn flush(&self) {}
}

fn init_logger(level: LevelFilter) {
    let logger = LOGGER.get_or_init(|| StderrLogger);
    log::set_logger(logger).expect("logger already initialized");
    log::set_max_level(level);
}

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    #[arg(short, long)]
    verbose: bool,

    network_interface: String,
}

fn main() {
    let cli = Cli::parse();

    if cli.verbose {
        init_logger(LevelFilter::Debug);
    } else {
        init_logger(LevelFilter::Info);
    }

    if let Err(error) = monitor_network(&cli.network_interface) {
        eprintln!("Transwarpmon failed: {}", error);
        process::exit(1);
    }
}

//! Command-line interface to STAMP.

mod args;
mod commands;
mod progress;

use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    let cli = args::Cli::parse();
    progress::init(cli.quiet);
    // The analyses share their work among the threads of this pool.
    let pool = stamp_core::stats::parallel::thread_pool(cli.threads);
    match pool.install(|| commands::run(cli)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

//! NeuroFlow CLI Binary
//! 
//! Main entry point for the neuroflow command-line application.

use std::env;
use std::process;
use neuroflow::cli::NeuroFlowCLI;

fn main() {
    let args: Vec<String> = env::args().collect();
    
    // Skip program name
    if args.len() < 2 {
        eprintln!("NeuroFlow v{}", neuroflow::VERSION);
        eprintln!("Usage: neuroflow [OPTIONS] -i INPUT OUTPUT");
        eprintln!("Use -h or --help for more information.");
        process::exit(1);
    }
    
    match NeuroFlowCLI::parse(&args[1..]) {
        Ok(cli) => {
            if let Err(e) = cli.run() {
                eprintln!("Error: {}", e);
                process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("Error parsing arguments: {}", e);
            process::exit(1);
        }
    }
}

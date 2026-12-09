//! La commande `naflow`.
#![forbid(unsafe_code)]

fn main() {
    let cwd = std::env::current_dir().unwrap_or_else(|_| ".".into());
    let code = naflow_cli::run(
        std::env::args().skip(1).collect(),
        &naflow_cli::host::RealHost,
        &cwd,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    std::process::exit(code);
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use hissabeth_lib::service::{OptionError, Scope, Workspace, data_dir};

fn open_workspace() -> Result<Workspace, String> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // A catalog that fails to load is reported and left out; the engine runs.
    if let Err(error) = hissabeth_lib::service::glass_catalogs::reload(&dir) {
        eprintln!("Glass catalogs: {error}");
    }
    Workspace::open(dir.join("system.json"))
}

/// Runs a batch script and exits by its outcome (see `service::headless`);
/// scripts are often agent-written, so their file paths are held to the same
/// scope as broker calls.
fn run_script(path: Option<&String>, scope: Result<Scope, OptionError>) -> ! {
    let path = path.map(std::path::Path::new);
    let (report, code) = hissabeth_lib::service::headless::run(path, scope, open_workspace);
    println!("{report}");
    std::process::exit(code)
}

fn execute() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();

    if args.iter().any(|a| a == "--detect-agents") {
        println!("{}", hissabeth_lib::agents::detect());
        Ok(())
    } else if args.iter().any(|a| a == "--configure-agents") {
        println!(
            "{}",
            hissabeth_lib::agents::configure(&[
                hissabeth_lib::preferences::Agent::Codex,
                hissabeth_lib::preferences::Agent::Claude
            ])
        );
        Ok(())
    } else if args.iter().any(|a| a == "--mcp") {
        hissabeth_lib::service::relay(Scope::from_args(&args)?)
    } else if args.iter().any(|a| a == "--engine") {
        let scope = Scope::from_args(&args);
        if let Some(index) = args.iter().position(|arg| arg == "--run") {
            run_script(args.get(index + 1), scope);
        }
        let scope = scope?;
        let engine = open_workspace()?;
        hissabeth_lib::service::serve(std::sync::Arc::new(std::sync::RwLock::new(engine)), scope)?;
        loop {
            std::thread::park()
        }
    } else {
        #[cfg(feature = "desktop")]
        {
            hissabeth_lib::run();
            Ok(())
        }
        #[cfg(not(feature = "desktop"))]
        {
            Err("Use --engine or --mcp".into())
        }
    }
}

fn main() {
    if let Err(e) = execute() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|arg| arg == "--hud-selftest") {
        let out_dir = args
            .get(pos + 1)
            .cloned()
            .unwrap_or_else(|| "hud-selftest".to_string());
        match youknowasr_lib::hud_selftest(&out_dir) {
            Ok(msg) => eprintln!("{msg}"),
            Err(err) => eprintln!("YouKnowASR HUD selftest failed: {err}"),
        }
        return;
    }
    if args.iter().any(|arg| arg == "--youknowasr-worker") {
        let catalog = match youknowasr_core::catalog::Catalog::official() {
            Ok(catalog) => catalog,
            Err(err) => {
                eprintln!("YouKnowASR worker catalog error: {err}");
                std::process::exit(1);
            }
        };
        if let Err(err) = youknowasr_core::process_worker::run_stdio_worker(&catalog) {
            eprintln!("YouKnowASR worker error: {err}");
            std::process::exit(1);
        }
        return;
    }

    youknowasr_lib::run();
}

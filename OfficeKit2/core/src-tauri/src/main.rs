#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `officekit2-core.exe --check-module <folder>`: validate a module folder and exit (no window).
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--check-module") {
        std::process::exit(officekit2_core_lib::check_module_cli(args.get(i + 1).map(String::as_str)));
    }
    officekit2_core_lib::run()
}

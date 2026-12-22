//! Native macOS entry point for Worklens (Ferro + AppKit).

mod dialogs;
mod host;
mod pages;
mod shell;
mod sidebar;
mod toolbar;
mod window_manager;

use ferro_macos_runtime::run;
use worklens_client_sdk::WorklensClient;
use worklens_desktop_core::WorklensApp;

use crate::host::WorklensHost;

fn main() {
    if let Some(exit_code) = worklens_client_sdk::maybe_run_service_from_args() {
        std::process::exit(exit_code);
    }

    let client = WorklensClient::new().expect("failed to initialize Worklens client runtime");
    if let Err(error) = client.ensure_service() {
        eprintln!("worklens service bootstrap warning: {error}");
    }

    run::<WorklensApp, _>(WorklensHost::new(client));
}

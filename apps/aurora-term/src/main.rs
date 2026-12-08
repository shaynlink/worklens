mod gui;

use aurora_bridge::{BridgeDaemon, BridgeRequest, BridgeResponse};
use aurora_core::ShellType;
use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "aurora-term",
    version,
    about = "AuroraTerm - Ultra-optimized native terminal"
)]
struct Cli {
    /// Start in headless daemon mode (zero graphical rendering, Unix socket only)
    #[arg(long)]
    headless: bool,

    /// Shell to launch (defaults to $SHELL or /bin/zsh)
    #[arg(short, long)]
    shell: Option<String>,

    /// Working directory for terminal startup
    #[arg(short, long)]
    cwd: Option<String>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Generate shell integration script
    Init {
        /// Shell type: zsh, bash, or fish
        shell: String,
    },
    /// Run a command directly inside an Aurora managed block
    Run {
        /// Command and arguments to execute
        #[arg(trailing_var_arg = true)]
        cmd: Vec<String>,
    },
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if let Some(exit_code) = worklens_client_sdk::maybe_run_service_from_args() {
        std::process::exit(exit_code);
    }

    let cli = Cli::parse();

    if let Some(Commands::Init { shell }) = cli.command {
        match ShellType::from_shell_name(&shell) {
            Some(sh) => {
                print!("{}", sh.script());
                return Ok(());
            }
            None => {
                eprintln!("Unsupported shell: {shell}. Available options: zsh, bash, fish");
                std::process::exit(1);
            }
        }
    }

    if let Some(Commands::Run { cmd }) = cli.command {
        if cmd.is_empty() {
            eprintln!("Error: no command provided to run.");
            std::process::exit(1);
        }
        let full_cmd = cmd.join(" ");
        println!("⚡ AuroraTerm executing in managed block: `{full_cmd}`");

        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async move {
            let daemon = BridgeDaemon::new();
            let resp = daemon.handle_request(BridgeRequest::Spawn {
                shell: Some("/bin/sh".to_owned()),
                cwd: cli.cwd,
                rows: 24,
                cols: 80,
            });
            if let BridgeResponse::Spawned { session_id } = resp {
                let write_data = format!("{full_cmd}\nexit $?\n").into_bytes();
                daemon.handle_request(BridgeRequest::Write {
                    session_id: session_id.clone(),
                    data: write_data,
                });

                let mut buf = [0_u8; 4096];
                loop {
                    match daemon.read_session_output(&session_id, &mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            let text = String::from_utf8_lossy(&buf[..n]);
                            print!("{text}");
                        }
                        Err(_) => break,
                    }
                    tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
                }
                daemon.handle_request(BridgeRequest::Kill { session_id });
            }
        });
        return Ok(());
    }

    if cli.headless {
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            println!("🚀 AuroraTerm Headless Daemon active (0% GPU / zero windowing overhead)");
            let _daemon = BridgeDaemon::new();
            println!("Listening for sessions on native Unix bridge...");
            let _ = tokio::signal::ctrl_c().await;
            println!("\nAuroraTerm Headless Daemon shut down cleanly.");
        });
        return Ok(());
    }

    gui::launch(cli.shell, cli.cwd);
    Ok(())
}

//! The `tern-wingman` program. Only what the Tern plugin and a task's agent run lives here: `serve` (the plugin's
//! child: the board, the keeper and the way to Tern), `exec` (a launcher left from the first design; the board's tabs now start omp itself), `turn-ended`
//! (the agent's turn-end report), `run` (a detached job of the flow) and `plugin write` (the plugin package, for
//! `tern plugin link`), and `install`, `update` and `uninstall` (flow/install). Every other command is the CLI (src/cli).
use tern_wingman::cli;
use std::io::Write;
use tw_board::serve::{run, Opts};

fn flag(a: &[String], name: &str) -> String { a.iter().position(|x| x == name).and_then(|i| a.get(i + 1)).cloned().unwrap_or_default() }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let code = match a.first().map(String::as_str) {
        Some("serve") => {
            tw_flow::runner::user_env();
            // The wire is a private copy of stdout; fd 1 itself becomes the null device, so no child can write into the wire.
            match tw_core::sys::take_stdout() { Ok(wire) => run(std::io::stdin(), wire, &Opts { binary: tw_core::store::files::VERSION.to_string(), tick_ms: 1000, keeper: true, relay: true }), Err(e) => { eprintln!("tern-wingman: cannot take stdout: {e}"); 1 } }
        }
        Some("exec") if a.len() >= 2 => tw_flow::exec::run(&a[1..]),
        Some("turn-ended") => { tw_flow::turn::turn_ended(&flag(&a, "--id"), &flag(&a, "--role"), &flag(&a, "--token"), flag(&a, "--round").parse().unwrap_or(0), &a[1..]); 0 }
        Some("run") if a.len() >= 3 => tw_flow::jobs::run_job(&a[1], &a[2], &a[3..]),
        Some("plugin") if a.get(1).map(String::as_str) == Some("write") && a.len() == 3 => match tw_flow::install::write_package(std::path::Path::new(&a[2]), tern_wingman::PLUGIN_FILES, &tw_core::store::files::bin()) { Ok(()) => 0, Err(e) => { eprintln!("tern-wingman: {e}"); 1 } },
        Some(c @ ("install" | "update" | "uninstall")) => tw_flow::install::main(c, &a[1..], tern_wingman::PLUGIN_FILES),
        Some("--version") => { println!("tern-wingman {}", tw_core::store::files::VERSION); 0 }
        Some(_) => cli::main(a),
        None => { print!("{}", cli::help::HELP); 2 }
    };
    let _ = std::io::stdout().flush();
    std::process::exit(code);
}

//! The server of arena: `arena-server [--listen <address>]`.

use std::process::ExitCode;

#[expect(
  clippy::disallowed_methods,
  reason = "the main thread starts the runtime of the server and blocks on it while it serves"
)]
#[tokio::main]
async fn main() -> ExitCode {
  let Err(fault) = arena_server::run(&std::env::args_os().skip(1).collect::<Vec<_>>()).await;
  eprintln!("{fault}");
  ExitCode::FAILURE
}

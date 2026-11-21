//! The server of arena: `arena-server [--listen <address>]`. On a system of Unix, the signal
//! SIGTERM, which `kill <pid>` sends, stops it with the exit code 0.

use std::process::ExitCode;

#[expect(
  clippy::disallowed_methods,
  reason = "the main thread starts the runtime of the server and blocks on it while it serves"
)]
#[tokio::main]
async fn main() -> ExitCode {
  guarded(serving(std::env::args_os().skip(1).collect())).await
}

/// Serves until the server cannot start, which gives the exit code of a failure.
async fn serving(arguments: Vec<std::ffi::OsString>) -> ExitCode {
  let Err(fault) = arena_server::run(&arguments).await;
  eprintln!("{fault}");
  ExitCode::FAILURE
}

/// Runs `serve` until it ends or the signal SIGTERM stops the server, which then exits with 0.
#[cfg(unix)]
#[expect(clippy::expect_used, reason = "a process of Unix can always listen to SIGTERM")]
async fn guarded(serve: impl Future<Output = ExitCode>) -> ExitCode {
  use tokio::signal::unix::{SignalKind, signal};
  let mut terminate = signal(SignalKind::terminate()).expect("a process listens to SIGTERM");
  tokio::select! {
    code = serve => code,
    _ = terminate.recv() => {
      println!("arena-server stops");
      ExitCode::SUCCESS
    }
  }
}

/// No signal stops the server on another system.
#[cfg(not(unix))]
async fn guarded(serve: impl Future<Output = ExitCode>) -> ExitCode {
  serve.await
}

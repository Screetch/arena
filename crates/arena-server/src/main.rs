//! The server of arena: `arena-server [--listen <address>]`. On a system of Unix, the signal
//! SIGTERM, which `kill <pid>` sends, stops it with the exit code 0.

use std::process::ExitCode;

#[expect(
  clippy::disallowed_methods,
  reason = "the main thread starts the runtime of the server and blocks on it while it serves"
)]
#[tokio::main]
async fn main() -> ExitCode {
  let stop = stopping();
  let arguments = std::env::args_os().skip(1).collect::<Vec<_>>();
  tokio::select! {
    ended = arena_server::run(&arguments) => {
      let Err(fault) = ended;
      eprintln!("{fault}");
      ExitCode::FAILURE
    }
    () = stop => {
      println!("arena-server stops");
      ExitCode::SUCCESS
    }
  }
}

/// The signal that stops the server, which it listens to before it serves.
#[cfg(unix)]
#[expect(clippy::expect_used, reason = "a process of Unix can always listen to SIGTERM")]
fn stopping() -> impl Future<Output = ()> {
  use tokio::signal::unix::{SignalKind, signal};
  let mut terminate = signal(SignalKind::terminate()).expect("a process listens to SIGTERM");
  async move {
    terminate.recv().await;
  }
}

/// No signal stops the server on another system.
#[cfg(not(unix))]
fn stopping() -> impl Future<Output = ()> {
  std::future::pending()
}

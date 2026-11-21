use std::ffi::OsString;
use std::net::SocketAddr;

use super::{Error, address};

fn given(words: &[&str]) -> Result<SocketAddr, Error> {
  address(&words.iter().map(OsString::from).collect::<Vec<_>>())
}

#[test]
fn the_server_listens_on_its_port_of_127_0_0_1_with_no_argument() {
  assert_eq!(given(&[]).ok(), Some(SocketAddr::from(([127, 0, 0, 1], 7800))));
}

#[test]
fn a_command_line_of_another_shape_is_a_usage_error() {
  for words in
    [&["--listen"][..], &["--listen", "localhost"], &["--listen", "127.0.0.1:9000", "again"]]
  {
    assert!(matches!(given(words), Err(Error::Usage)), "{words:?}");
  }
}

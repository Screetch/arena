use std::ffi::OsString;

use arena_sim::moves::{PackKind, Placing};

use super::{Error, Options, options};

fn given(words: &[&str]) -> Result<Options, Error> {
  options(&words.iter().map(OsString::from).collect::<Vec<_>>())
}

fn at(address: &str, placing: Placing) -> Options {
  Options { address: address.parse().expect("an address"), placing }
}

#[test]
fn the_server_listens_on_its_port_of_127_0_0_1_with_heals_on_the_spots_with_no_argument() {
  assert_eq!(given(&[]).ok(), Some(at("127.0.0.1:7800", Placing::Spots)));
}

#[test]
fn the_flags_choose_the_address_and_the_packs_in_any_order() {
  let cases = [
    (&["--pickups", "air"][..], at("127.0.0.1:7800", Placing::Air(PackKind::Heal))),
    (
      &["--pickups", "doom", "--listen", "0.0.0.0:9000"],
      at("0.0.0.0:9000", Placing::Air(PackKind::Doom)),
    ),
    (&["--listen", "127.0.0.1:9000", "--pickups", "spots"], at("127.0.0.1:9000", Placing::Spots)),
  ];
  for (words, options) in cases {
    assert_eq!(given(words).ok(), Some(options), "{words:?}");
  }
}

#[test]
fn a_command_line_of_another_shape_is_a_usage_error() {
  let cases = [
    &["--listen"][..],
    &["--listen", "localhost"],
    &["--listen", "127.0.0.1:9000", "again"],
    &["--pickups", "heal"],
    &["--speed", "2"],
  ];
  for words in cases {
    assert!(matches!(given(words), Err(Error::Usage)), "{words:?}");
  }
}

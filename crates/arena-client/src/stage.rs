//! What the window shows: the sign-in screen until the player plays under a name that he took,
//! then the play on the server, and the sign-in screen again, with the reason, when the play ends.

use winit::keyboard::{Key, NamedKey};

use crate::login::{Fault, Login, Sent, placed};
use crate::online::Transport;
use crate::play::{Play, Shown};

/// The sign-in screen and the play of a window.
pub struct Stage<T> {
  login: Login,
  play: Play<T>,
  size: [u32; 2],
  pointer: [f64; 2],
  signing: bool,
}

impl<T: Transport> Stage<T> {
  /// The stage of a window of `size` pixels, which connects through `transport`. It opens on the
  /// sign-in screen, and signs in at once under `name` when it is given.
  pub fn new(size: [u32; 2], transport: T, name: Option<&str>) -> Self {
    let login = Login::new(name.unwrap_or_default());
    let play = Play::new(size, transport);
    let mut stage = Self { login, play, size, pointer: [0.0; 2], signing: true };
    if name.is_some() {
      stage.key(&Key::Named(NamedKey::Enter), true, true);
    }
    stage
  }

  /// The sign-in screen, while the window shows it.
  pub fn signing(&self) -> Option<&Login> {
    self.signing.then_some(&self.login)
  }

  /// The play on the server.
  pub fn play(&self) -> &Play<T> {
    &self.play
  }

  /// Fits the stage to a window of `size` pixels.
  pub fn resize(&mut self, size: [u32; 2]) {
    self.size = size;
    self.play.resize(size);
  }

  /// Holds or lets go `key`, held with no modifier when `plain`. On the sign-in screen, a key
  /// that ends a name that the server changed ends the connection too.
  pub fn key(&mut self, key: &Key, pressed: bool, plain: bool) {
    if !self.signing {
      self.play.key(key, pressed);
      return;
    }
    if !pressed {
      return;
    }
    let taken = taken(&self.login);
    let sent = self.login.key(key, plain);
    if taken && !self::taken(&self.login) && sent != Some(Sent::Accept) {
      self.play.leave();
    }
    self.sent(sent);
  }

  /// Moves the pointer to the pixel `at` of the window.
  pub fn point(&mut self, at: [f64; 2]) {
    self.pointer = at;
    if self.signing {
      self.login.point(self.boxed(at));
    } else {
      self.play.point(at);
    }
  }

  /// Hides the pointer of the game of the play, since the pointer left the window.
  pub fn leave_window(&mut self) {
    self.play.leave_window();
  }

  /// Holds or lets go the button of the pointer.
  pub fn button(&mut self, pressed: bool) {
    if !self.signing {
      self.play.button(pressed);
    } else if pressed {
      self.login.press(self.boxed(self.pointer));
    } else {
      let sent = self.login.release(self.boxed(self.pointer));
      self.sent(sent);
    }
  }

  /// Lets go each key and the button of the play, and sends these intents at once, as when the
  /// window loses the focus or stops to show.
  pub fn away(&mut self) {
    self.play.away();
  }

  /// Turns the wheel of the pointer, down or up.
  pub fn wheel(&mut self, down: bool) {
    if !self.signing {
      self.play.wheel(down);
    }
  }

  /// Plays the frame at `now` seconds, and gives what the play shows. A play that ends shows the
  /// sign-in screen with its reason, and a name that the server changed shows there as a fault.
  pub fn frame(&mut self, now: f64) -> Shown {
    let shown = self.play.frame(now);
    if let Some(why) = self.play.ended() {
      self.signing = true;
      self.login.show(Fault::Server(sentence(&why)));
    } else if let Some(given) = self.play.name()
      && self.signing
      && !taken(&self.login)
    {
      if given == self.login.name() {
        self.signing = false;
      } else {
        let (asked, given) = (self.login.name().to_owned(), given.to_owned());
        self.login.show(Fault::Taken { asked, given });
      }
    }
    if self.signing {
      self.login.tick();
    }
    shown
  }

  fn sent(&mut self, sent: Option<Sent>) {
    match sent {
      Some(Sent::Join(name)) => self.play.join(&name),
      Some(Sent::Accept) => self.signing = false,
      None => {}
    }
  }

  /// The point of the box under the pixel `at` of the window.
  fn boxed(&self, at: [f64; 2]) -> [f64; 2] {
    let (scale, corner) = placed(self.size);
    [(at[0] - corner[0]) / scale, (at[1] - corner[1]) / scale]
  }
}

fn taken(login: &Login) -> bool {
  matches!(login.fault(), Some(Fault::Taken { .. }))
}

/// `why` as a sentence: its first letter in capital, and a full stop at its end.
fn sentence(why: &str) -> String {
  let mut characters = why.chars();
  let first = characters.next().map(|first| first.to_uppercase().collect::<String>());
  format!("{}{}.", first.unwrap_or_default(), characters.as_str())
}

#[cfg(test)]
mod tests;

//! The map on a target: the tiles that a view shows, each measured once for each scale and kept.

use std::collections::HashMap;

use arena_sim::map::Scenery;

use crate::backdrop::Behind;
use crate::cells::{BACK, Glyph, Grid, Ground, TILE};
use crate::chat::{self, Chat};
use crate::creation::Creation;
use crate::creation::alone;
use crate::down;
use crate::feed::{self, Block};
use crate::font::{Family, Font, Glyphs, PAD, Writing, Written};
use crate::halo::Halo;
use crate::hit;
use crate::hud;
use crate::living::{self, Baseline, Fill, Letter, Piece, Reflection};
use crate::lobby::{Hall, Lobby};
use crate::login::{self, Login, placed};
use crate::menu::{Figure, Menu, Options, Quality, Roster};
use crate::notes::{self, Cut, Letters, Notes};
use crate::paint::{Mirror, Painter, Plan, Tile};
use crate::picture::{self, Anchor, Line, Mark, Picture};
use crate::play::{Hit, Named, Shown};
use crate::scores::{self, Scores};
use crate::sprites::{self, Drawn, Frame, Sprite};
use crate::stage::{Part, fit};
use crate::veil;
use crate::view::{Spot, View};

/// The black glow of the name of a fighter: the blur of its shadow and its offset, in pixels.
const GLOW: Shadow = (2.0, [0.0; 2]);

/// The tiles of a map that the painter drew at the scale of the last view.
///
/// The screen measures the glyphs of a tile once for each map and each scale and keeps them until
/// the map or the scale changes, so a tile that comes back into view is not measured again, and a
/// new map keeps no tile of the old one. A tile with no glyph holds
/// no texture. The textures are the costly part to keep: the screen holds at most twice the
/// tiles that the last view showed, and forgets first the texture that it showed least lately.
pub struct Screen<G> {
  painter: Painter<G>,
  /// The ground of the map of the kept tiles.
  ground: Option<Ground>,
  /// The tiles of the layers behind Dusk Valley.
  behind: Behind,
  /// The grid of the kept tiles.
  grid: Option<Grid>,
  glyphs: HashMap<(u16, u16), Vec<Glyph>>,
  kept: HashMap<(u16, u16), Kept>,
  frame: u64,
  /// The veil at full opacity, drawn for the size of the view that showed it last.
  veil: Option<([u32; 2], Tile)>,
  /// The screen of a death, drawn for the size of the view and the killer that showed it last.
  down: Option<(Mourned, Tile)>,
  /// The log of the fights, drawn for its last texts, with the pixel of its top left corner.
  log: Option<Texts>,
  /// The message of a kill at full opacity, drawn for its last texts, with the pixel of its top
  /// left corner.
  said: Option<Texts>,
  /// The parts of the sign-in screen, of the lobby, of the screen that creates a room or of the
  /// menu that showed last.
  stage: Layer,
  /// The parts of the board of the scores that showed last.
  board: Layer,
  /// The parts of the button of the scores that showed last.
  button: Layer,
  /// The texts of the line of the score that showed last.
  line: Layer,
  /// The lines of the chat of the room that showed last, with their shadow.
  talk: Layer,
  /// The tabs and the field of the chat of the room that showed last.
  field: Layer,
  /// The textures of the notes that showed last.
  notes: Vec<Inked>,
  /// The textures of the names that the last frame showed, by their text and the bits of their
  /// size.
  names: HashMap<(String, u64), Writ>,
  /// The textures of the figures of the cards that the last frame of the menu showed, each with
  /// the pixel of its top left corner and what it was drawn for.
  figures: Vec<(Pose, (Tile, [i32; 2]))>,
  /// The texture of the halo of each team at full opacity, drawn for the size of the halos that
  /// showed last.
  halos: Vec<(Halo, Tile)>,
  /// The dark back of the window with its red glow, under the sign-in screen, the lobby and the
  /// screen that creates a room, drawn for the size of the window that showed it last.
  glow: Option<([u32; 2], Tile)>,
  /// The textures of the logo under the form of the sign-in screen, each with the pixel of its top
  /// left corner, drawn for the size of the window that showed them last.
  backdrop: Option<([u32; 2], Tiles)>,
  /// The texture of each character of the scenery that lives on the map, by its character, its
  /// colour and the bits of its size, with the character as its font wrote it, for the size of the
  /// last frame.
  letters: HashMap<(char, [u8; 3], u64), Writ>,
  /// A texture of one pixel of each colour of the plain rectangles of that scenery.
  fills: HashMap<[u8; 3], Tile>,
}

/// What the figure of a card of the menu is drawn for: its matrix from its units to pixels, the
/// place of the units of the stage, its card in units, its steps, its opacity, its time and the
/// quality of the graphics.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
  matrix: [f64; 6],
  placed: Placed,
  card: [f64; 4],
  steps: u32,
  opacity: f64,
  time: f64,
  quality: Quality,
}

impl Pose {
  /// What `figure` is drawn for on a stage whose units of `scale` pixels start at the pixel
  /// `corner`, at `quality`.
  fn of(figure: &Figure<'_>, placed @ (scale, corner): Placed, quality: Quality) -> Self {
    let units = figure.matrix;
    let [x, y] = [0, 1].map(|axis| corner[axis] + units[axis + 4] * scale);
    let matrix = [units[0] * scale, units[1] * scale, units[2] * scale, units[3] * scale, x, y];
    let Figure { card, steps, opacity, time, .. } = *figure;
    Self { matrix, placed, card, steps, opacity, time, quality }
  }
}

/// Textures, each with the pixel of its top left corner.
type Tiles = Vec<(Tile, [i32; 2])>;

/// A part of a screen, with its textures, each with the pixel of its top left corner.
type Staged = (Part, Vec<(Tile, [i32; 2])>);

/// The parts of a screen that showed last, drawn for their place, and the textures of the texts
/// that they showed as parts of their own, each with the shadow of the layer, if any.
#[derive(Default)]
struct Layer {
  staged: Option<(Placed, Vec<Staged>)>,
  writs: HashMap<Pen, Writ>,
  shadow: Option<Shadow>,
}

/// The black shadow of a text: its blur, as a canvas blurs a shadow, and its offset, in pixels.
type Shadow = (f64, [f64; 2]);

/// The textures of a note that showed last, drawn for its letters at a scale of pixels for each
/// unit: its text, with the pixel of the middle of the text in it and its size in pixels, and the
/// left end, the middle and the right end of its bar, which its cut cut.
struct Inked {
  letters: Letters,
  scale: f64,
  text: (Tile, [f64; 2], [u32; 2]),
  bar: [Tile; 3],
  cut: Cut,
}

/// The scale of the units of a screen in pixels, and the pixel at which its units start.
type Placed = (f64, [f64; 2]);

/// The text, the font, the bits of the size in pixels and the colour of a text that a part shows
/// alone.
type Pen = (String, Font, u64, [u8; 3]);

/// The texture of a text that a part shows alone, with the text as its font wrote it.
type Writ = (Tile, Written);

/// A block of texts, and its texture with the pixel of its top left corner, or none when it holds
/// no text.
type Texts = (Block, Option<(Tile, [i32; 2])>);

/// The size of a view and the name of the killer, if any, for which the screen of a death draws.
type Mourned = ([u32; 2], Option<String>);

struct Kept {
  tile: Option<Tile>,
  shown: u64,
}

impl<G: Glyphs + Writing> Screen<G> {
  /// The screen that `painter` draws.
  pub fn new(painter: Painter<G>) -> Self {
    let (glyphs, kept) = (HashMap::new(), HashMap::new());
    let (veil, down, log, said) = (None, None, None, None);
    let (stage, board, button) = (Layer::default(), Layer::default(), Layer::default());
    let line = Layer { shadow: Some(notes::SHADOW), ..Layer::default() };
    let (names, figures, grid, halos) = (HashMap::new(), Vec::new(), None, Vec::new());
    Self {
      painter,
      ground: None,
      behind: Behind::default(),
      grid,
      glyphs,
      kept,
      frame: 0,
      veil,
      down,
      log,
      said,
      stage,
      board,
      button,
      line,
      talk: Layer::default(),
      field: Layer::default(),
      notes: Vec::new(),
      names,
      figures,
      halos,
      glow: None,
      backdrop: None,
      letters: HashMap::new(),
      fills: HashMap::new(),
    }
  }

  /// Draws on `target` the part of the map that `view` shows, and over it what the play shows: the
  /// characters of its sprites in their order, the name of each fighter over them, the veil, the
  /// screen of a death, the counter of the hits, the log of the fights, the message of a kill, the
  /// chat of the room, the scores of the room or the line of the score, the notes, and the pointer
  /// of the game over all.
  pub fn draw(&mut self, view: &View, shown: &Shown, target: &wgpu::TextureView) {
    self.world(view, shown, &[], target);
  }

  /// Draws the menu of `roster` and `options` on its stage, as [`Screen::staged`] keeps its
  /// parts, with the figures of its cards over them, over what [`Screen::draw`] draws of `view`
  /// and `shown`. The screen draws again only a figure that moved or that changes its light.
  pub fn menu(
    &mut self,
    view: &View,
    shown: &Shown,
    menu: &Menu,
    (roster, options): (Roster<'_>, Options),
    target: &wgpu::TextureView,
  ) {
    let placed = fit(view.size());
    let parts = menu.parts(roster, options, placed.0, units(self.painter.font(), placed.0));
    let mut over = self.stage.parted(&self.painter, parts, placed);
    let screen = view.size().map(f64::from);
    let mut kept = std::mem::take(&mut self.figures);
    for figure in menu.figures(roster.role) {
      let pose = Pose::of(&figure, placed, options.quality);
      let at = kept.iter().position(|(drawn, _)| *drawn == pose);
      let tile =
        at.map_or_else(|| self.figure(&figure, &pose, screen), |at| kept.swap_remove(at).1);
      over.push(tile.clone());
      self.figures.push((pose, tile));
    }
    self.world(view, shown, &over, target);
  }

  /// The texture of the characters of `figure` for `pose` on a screen of `screen` pixels, cut to
  /// the pixels of its card, with the pixel of its top left corner.
  #[expect(clippy::expect_used, reason = "the figure of a card lies on the stage, in few cells")]
  fn figure(&mut self, figure: &Figure<'_>, pose: &Pose, screen: [f64; 2]) -> (Tile, [i32; 2]) {
    let frame = Frame { screen, time: figure.time, quality: pose.quality };
    let drawn = sprites::figure(figure.clip, pose.matrix, frame);
    let drawn = drawn.expect("the figure of a card lies on the stage").faded(figure.opacity);
    let patch = drawn.patch;
    let (left, size) = extent(pose.placed, pose.card);
    let cells = [patch.columns, patch.rows].map(u32::from);
    let cell = [patch.width, patch.height];
    let start = [patch.x0, patch.y0];
    let end = [0, 1].map(|axis| start[axis] + f64::from(cells[axis] * cell[axis]));
    let before = [0, 1].map(|axis| whole(left[axis] - start[axis]));
    let after = [0, 1].map(|axis| whole(end[axis] - left[axis] - f64::from(size[axis])));
    let trim = [before[0], before[1], after[0], after[1]];
    let plan = Plan { cells, cell, margin: 0, trim };
    (self.painter.bake(plan, &drawn.glyphs), left.map(pixel))
  }

  /// Keeps the texture of each tile of the map that `view` shows, and gives these tiles. A new map
  /// or a new scale drops each tile that the screen kept.
  fn ground(&mut self, view: &View) -> Vec<Spot> {
    let (map, grid) = (*view.map(), Grid::new(view.scale()));
    let ground = match self.ground.take() {
      Some(ground) if *ground.map() == map => ground,
      _ => {
        self.grid = None;
        Ground::new(&map)
      }
    };
    let ground = self.ground.insert(ground);
    if self.grid != Some(grid) {
      self.glyphs.clear();
      self.kept.clear();
      self.grid = Some(grid);
    }
    self.frame += 1;
    let spots = view.tiles(&grid);
    for spot in &spots {
      let at = (spot.column, spot.row);
      let kept = self.kept.entry(at).or_insert_with(|| {
        let glyphs =
          self.glyphs.entry(at).or_insert_with(|| grid.tile(ground, spot.column, spot.row));
        let cells = [u32::from(TILE); 2];
        let plan = Plan { cells, cell: [grid.cell(); 2], margin: 0, trim: [0; 4] };
        Kept { tile: (!glyphs.is_empty()).then(|| self.painter.bake(plan, glyphs)), shown: 0 }
      });
      kept.shown = self.frame;
    }
    spots
  }

  /// Draws what [`Screen::draw`] says, with the textures of `over` over all, each with the pixel of
  /// its top left corner.
  fn world(
    &mut self,
    view: &View,
    shown: &Shown,
    over: &[(Tile, [i32; 2])],
    target: &wgpu::TextureView,
  ) {
    let behind = match view.map().scenery {
      Scenery::Grey => Vec::new(),
      Scenery::Dusk => self.behind.tiles(&mut self.painter, view, shown.time),
    };
    let spots = self.ground(view);
    let mut baked: Vec<(Tile, [i32; 2])> = Vec::new();
    for sprite in &shown.sprites {
      match sprite {
        Sprite::Cells(drawn) => baked.extend(self.sprite(drawn)),
        Sprite::Halo(halo) => baked.push(self.halo(halo)),
        Sprite::Living { pieces, figures } => baked.extend(self.living(view, pieces, figures)),
      }
    }
    let mut names = HashMap::new();
    baked.extend(shown.names.iter().map(|named| self.name(named, &mut names)));
    self.names = names;
    if shown.veil > 0.0 {
      baked.push((self.veil(view.size()).faded(shown.veil), [0, 0]));
    }
    if let Some(down) = &shown.down {
      baked.push((self.down(view.size(), down.killer.as_deref()).clone(), [0, 0]));
    }
    baked.extend(shown.hit.iter().map(|hit| self.hit(hit, shown.quality)));
    baked.extend(shown.streak.iter().flat_map(|drawn| self.sprite(drawn)));
    baked.extend(self.feed(view.size(), &shown.feed));
    baked.extend(self.chat(view.size(), &shown.chat));
    if let Some(scores) = &shown.scores {
      baked.extend(self.scores(view.size(), scores));
    }
    baked.extend(self.notes(view.size(), &shown.notes));
    baked.extend(shown.pointer.iter().flat_map(|drawn| self.sprite(drawn)));
    let mut tiles: Vec<(&Tile, [i32; 2])> = spots
      .iter()
      .filter_map(|spot| {
        let kept = self.kept.get(&(spot.column, spot.row));
        kept.and_then(|kept| kept.tile.as_ref()).map(|tile| (tile, spot.origin))
      })
      .collect();
    let behind = (behind.iter())
      .filter_map(|&(layer, at, origin)| self.behind.tile(layer, at).map(|tile| (tile, origin)));
    tiles.splice(0..0, behind);
    tiles.extend(baked.iter().chain(over).map(|(tile, origin)| (tile, *origin)));
    self.painter.paint(target, view.size(), BACK, &tiles);
    while self.kept.len() > 2 * spots.len() {
      let oldest = self.kept.iter().min_by_key(|(_, kept)| kept.shown).map(|(&at, _)| at);
      oldest.and_then(|at| self.kept.remove(&at));
    }
  }

  /// Draws the sign-in screen of `login` on a target of `size` pixels: the dark window with its red
  /// glow, the halo of the logo, the glow of its strokes and the logo, which it keeps for the size
  /// of the window, then the parts of the form, as [`Layer::parted`] keeps them.
  pub fn login(&mut self, login: &Login, size: [u32; 2], target: &wgpu::TextureView) {
    if self.backdrop.as_ref().is_none_or(|(kept, _)| *kept != size) {
      self.backdrop = Some((size, self.backdrop(size)));
    }
    let placed = placed(size);
    let parts = login.parts(placed.0, units(self.painter.font(), placed.0));
    let form = self.stage.parted(&self.painter, parts, placed);
    let glow = self.glow(size);
    let logo = self.backdrop.iter().flat_map(|(_, tiles)| tiles);
    let tiles: Vec<(&Tile, [i32; 2])> = [(&glow, [0, 0])]
      .into_iter()
      .chain(logo.chain(&form).map(|(tile, corner)| (tile, *corner)))
      .collect();
    self.painter.paint(target, size, login::BACK, &tiles);
  }

  /// The texture of the dark back of a window of `size` pixels with its red glow, which the
  /// graphics adapter draws again only for a new size.
  fn glow(&mut self, size: [u32; 2]) -> Tile {
    if self.glow.as_ref().is_some_and(|(drawn, _)| *drawn != size) {
      self.glow = None;
    }
    let (centre, radius) = login::glowing(size);
    let painter = &self.painter;
    let drawn = || (size, painter.radial(size, centre, radius, &login::GLOW));
    self.glow.get_or_insert_with(drawn).1.clone()
  }

  /// The textures under the form of the sign-in screen on a window of `size` pixels, each with the
  /// pixel of its top left corner: the halo of the logo, which the graphics adapter draws as a
  /// circle that it squashes to half its height, the logo, and the glow of its strokes, which the
  /// graphics adapter blurs from the logo.
  fn backdrop(&self, size: [u32; 2]) -> Tiles {
    let (heart, wide) = login::halo(size);
    let edge = whole((2.0 * wide).ceil());
    let mid = f64::from(edge) / 2.0;
    let ring = self.painter.radial([edge, edge], [mid; 2], wide, &login::HALO);
    let ring = ring.stretched([edge, edge.div_ceil(2)]);
    let ring_at = [heart[0] - mid, heart[1] - mid / 2.0].map(|at| pixel(at.round()));
    let stage = fit(size);
    let (blur, shade, opacity) = login::SHINE;
    let [x, y, w, h] = login::logo_rect();
    let reach = 1.5 * blur + 1.0;
    let rect = [x - reach, y - reach, w + 2.0 * reach, h + 2.0 * reach];
    let (logo, at) = marked(&self.painter, &login::logo(), stage, rect);
    let colour = shade.map(|channel| f64::from(channel) / 255.0);
    let shine =
      self.painter.glow(&logo, blur / 2.0 * stage.0, [colour[0], colour[1], colour[2], opacity]);
    vec![(ring, ring_at), (shine, at), (logo, at)]
  }

  /// Draws the lobby on its stage at the centre of a target of `size` pixels, as
  /// [`Screen::staged`] draws its parts.
  pub fn lobby(&mut self, lobby: &Lobby, hall: &Hall, size: [u32; 2], target: &wgpu::TextureView) {
    let placed = fit(size);
    let parts = lobby.parts(hall, units(self.painter.font(), placed.0));
    self.staged(parts, placed, size, target);
  }

  /// Draws the screen that creates a room, with the rooms of `hall`, on its stage at the centre of
  /// a target of `size` pixels, as [`Screen::staged`] draws its parts.
  pub fn creation(
    &mut self,
    creation: &Creation,
    hall: &Hall,
    size: [u32; 2],
    target: &wgpu::TextureView,
  ) {
    let placed = fit(size);
    let parts = creation.parts(hall, placed.0, units(self.painter.font(), placed.0));
    self.staged(parts, placed, size, target);
  }

  /// Draws `parts` in their order, whose units of `scale` pixels start at the pixel `corner`, on
  /// the dark back with its red glow of the sign-in screen, on a target of `size` pixels, as
  /// [`Layer::parted`] keeps them.
  fn staged(
    &mut self,
    parts: Vec<Part>,
    placed: Placed,
    size: [u32; 2],
    target: &wgpu::TextureView,
  ) {
    let tiles = self.stage.parted(&self.painter, parts, placed);
    let glow = self.glow(size);
    let tiles: Vec<(&Tile, [i32; 2])> = [(&glow, [0, 0])]
      .into_iter()
      .chain(tiles.iter().map(|(tile, corner)| (tile, *corner)))
      .collect();
    self.painter.paint(target, size, login::BACK, &tiles);
  }

  /// The textures of `scores` on a view of `size` pixels, each with the pixel of its top left
  /// corner: the board while they are open, else the line of the score, then the button over them.
  /// Each keeps its parts as [`Layer::parted`] says, so a frame with no change draws nothing, a
  /// board that opens again draws only what changed while it was shut, and the line draws again
  /// only a text whose value changes.
  fn scores(&mut self, size: [u32; 2], scores: &Scores) -> Vec<(Tile, [i32; 2])> {
    let font = self.painter.font();
    let mut tiles = match scores {
      Scores::Open(board) => {
        let placed = scores::board_at(size);
        let parts = board.parts(size, units(font, placed.0));
        self.board.parted(&self.painter, parts, placed)
      }
      Scores::Shut(tally) => {
        let placed = notes::line_at(size);
        let width = units(font, placed.0);
        let parts = tally.lines(&width).into_iter().map(|line| alone(line, &width)).collect();
        self.line.parted(&self.painter, parts, placed)
      }
    };
    let placed = scores::button_at(size);
    let parts = scores::button(matches!(scores, Scores::Open(_)), units(font, placed.0));
    tiles.extend(self.button.parted(&self.painter, parts.into(), placed));
    tiles
  }

  /// The texture of the veil at full opacity on a view of `size` pixels, which the screen draws
  /// again only for a new size.
  fn veil(&mut self, size: [u32; 2]) -> &Tile {
    if self.veil.as_ref().is_some_and(|(drawn, _)| *drawn != size) {
      self.veil = None;
    }
    let painter = &self.painter;
    &self.veil.get_or_insert_with(|| (size, painter.picture(&veil::picture(size)))).1
  }

  /// The texture of the screen of a death on a view of `size` pixels, with the name of the killer,
  /// if any, which the screen draws again only for a new size or a new killer.
  fn down(&mut self, size: [u32; 2], killer: Option<&str>) -> &Tile {
    let key = (size, killer.map(str::to_owned));
    if self.down.as_ref().is_some_and(|(drawn, _)| *drawn != key) {
      self.down = None;
    }
    let painter = &self.painter;
    let drawn = || (key, painter.picture(&down::picture(size, killer, painter.font())));
    &self.down.get_or_insert_with(drawn).1
  }

  /// The texture of the name of a fighter, white with a black glow, at the opacity of its fighter,
  /// with the pixel of its top left corner. The screen draws again only a name whose text and size
  /// the last frame did not show, and keeps in `shown` the names of this frame.
  fn name(&mut self, named: &Named, shown: &mut HashMap<(String, u64), Writ>) -> (Tile, [i32; 2]) {
    let key = (named.name.clone(), named.size.to_bits());
    let (last, painter) = (&mut self.names, &self.painter);
    let (tile, written) = &*shown.entry(key).or_insert_with_key(|key| {
      let font = Family::SansSerif.into();
      let (text, at, anchor) = (named.name.clone(), [0.0; 2], Anchor::Top);
      let line = Line { text, at, font, size: named.size, colour: [255; 3], anchor };
      last.remove(key).unwrap_or_else(|| writ(painter, &line, named.size, Some(GLOW)))
    });
    let [x, y] = named.at;
    let corner = [x - written.width / 2.0 - written.origin[0], y - written.origin[1]];
    (tile.faded(named.opacity), corner.map(|at| pixel(at.round())))
  }

  /// The textures of the log of `feed` and of its message of a kill at its opacity on a view of
  /// `size` pixels, each with the pixel of its top left corner. The screen draws each block again
  /// only when its texts change.
  fn feed(&mut self, size: [u32; 2], feed: &feed::Feed) -> Vec<(Tile, [i32; 2])> {
    let (scale, font) = (feed::scale(size), self.painter.font());
    let width = |text: &str, face: Font, units: f64| font.width(text, face, units * scale) / scale;
    let (log, said) = (feed.log(size, width), feed.message(size, width));
    let mut drawn: Vec<(Tile, [i32; 2])> =
      kept(&self.painter, &mut self.log, log).into_iter().collect();
    let message = said.and_then(|said| kept(&self.painter, &mut self.said, said));
    drawn.extend(message.map(|(tile, corner)| (tile.faded(feed.opacity()), corner)));
    drawn
  }

  /// The textures of `chat` on a view of `size` pixels, each with the pixel of its top left corner,
  /// on the stage at the top left of the view that [`feed::scale`] fits: its lines, each with its
  /// shadow, then its tabs and its field. Each layer keeps its parts as [`Layer::parted`] says, so
  /// a frame draws again only a line, a tab or a field whose marks change.
  fn chat(&mut self, size: [u32; 2], chat: &Chat) -> Vec<(Tile, [i32; 2])> {
    let placed = (feed::scale(size), [0.0; 2]);
    let width = units(self.painter.font(), placed.0);
    self.talk.shadow = Some(chat::shadow(placed.0));
    let mut tiles = self.talk.parted(&self.painter, chat.log(&width), placed);
    tiles.extend(self.field.parted(&self.painter, chat.field(&width), placed));
    tiles
  }

  /// The textures of `notes` on a view of `size` pixels, each at the opacity of its note, with the
  /// pixel of its top left corner: the text of each note, then the left end, the middle and the
  /// right end of its bar, which the graphics adapter moves and stretches to the pose of the note.
  /// The screen draws a note once for each scale, and keeps it while it shows.
  fn notes(&mut self, size: [u32; 2], notes: &Notes) -> Vec<(Tile, [i32; 2])> {
    let scale = hud::scale(size);
    let mut kept = std::mem::take(&mut self.notes);
    let mut tiles = Vec::new();
    for note in notes.shown() {
      let letters = note.letters(units(self.painter.font(), scale));
      let at = kept
        .iter()
        .position(|inked| inked.letters == letters && inked.scale.to_bits() == scale.to_bits());
      let inked = at.map_or_else(|| self.inked(letters, scale), |at| kept.swap_remove(at));
      let pose = note.pose(size, inked.letters.width);
      let (tile, middle, drawn) = &inked.text;
      let (corner, shown) = pose.text(scale, *middle, *drawn);
      tiles.push((tile.stretched(shown).faded(pose.opacity), corner));
      for (tile, (corner, shown)) in inked.bar.iter().zip(pose.bar(scale, &inked.cut)) {
        tiles.push((tile.stretched(shown).faded(pose.opacity), corner));
      }
      self.notes.push(inked);
    }
    tiles
  }

  /// The textures of a note of `letters` at `scale` pixels for each unit.
  fn inked(&self, letters: Letters, scale: f64) -> Inked {
    let (picture, middle) = letters.picture(scale, self.painter.font());
    let text = (self.painter.picture(&picture), middle, picture.size());
    let bar = letters.bar(scale).map(|picture| self.painter.picture(&picture));
    Inked { cut: letters.cut(scale), letters, scale, text, bar }
  }

  /// The texture of the counter of the hits at `quality`, with the pixel of its top left corner.
  fn hit(&self, shown: &Hit, quality: Quality) -> (Tile, [i32; 2]) {
    let font = self.painter.font();
    let (picture, corner) = hit::picture(&shown.clip, shown.matrix, font, quality.detail());
    (self.painter.picture(&picture), corner)
  }

  /// The texture of `halo` at its opacity, with the pixel of its top left corner. The graphics
  /// adapter draws the halo of a team once for each size, and the screen keeps it while the halos
  /// keep their size.
  fn halo(&mut self, halo: &Halo) -> (Tile, [i32; 2]) {
    let size = |one: &Halo| (one.rect[2], one.rect[3], one.radius);
    self.halos.retain(|(kept, _)| size(kept) == size(halo));
    let at = self.halos.iter().position(|(kept, _)| kept.team == halo.team).unwrap_or_else(|| {
      let [_, _, width, height] = halo.rect;
      let centre = [width / 2.0, height / 2.0];
      let pixels = [width, height].map(|side| whole(side.round()));
      let tile = self.painter.radial(pixels, centre, halo.radius, &halo.stops());
      self.halos.push((*halo, tile));
      self.halos.len() - 1
    });
    let corner = [halo.rect[0], halo.rect[1]].map(|at| pixel(at.round()));
    (self.halos[at].1.faded(halo.opacity), corner)
  }

  /// The textures of the marks of the scenery that lives on the map, `pieces`, on `view`, in their
  /// order, each with the pixel of its top left corner. Each character is a texture that the
  /// screen draws once for each size, and each plain rectangle a texture of one pixel that the
  /// graphics adapter stretches, so a frame draws on the processor only a character that it does
  /// not hold yet.
  fn living(
    &mut self,
    view: &View,
    pieces: &[Piece],
    figures: &[Option<Drawn>],
  ) -> Vec<(Tile, [i32; 2])> {
    let (matrix, size) = (view.matrix(), living::cell(view.scale()) * view.scale());
    self.letters.retain(|&(_, _, bits), _| bits == size.to_bits());
    let mut tiles = Vec::with_capacity(pieces.len());
    for piece in pieces {
      match piece {
        Piece::Fill(fill) => tiles.extend(self.fill(matrix, fill)),
        Piece::Letter(letter) => tiles.push(self.letter(matrix, size, letter)),
        Piece::Reflection(reflection) => {
          let figure = figures.get(reflection.person).and_then(Option::as_ref);
          tiles.extend(figure.and_then(|drawn| self.reflection(matrix, drawn, reflection)));
        }
      }
    }
    tiles
  }

  /// The texture of the reflection of the figure of `drawn` in a pond, as `reflection` places it
  /// and `matrix` takes it to the pixels of the window, at its opacity, with the pixel of its top
  /// left corner. The graphics adapter turns, squashes and cuts the figure.
  fn reflection(
    &mut self,
    matrix: [f64; 6],
    drawn: &Drawn,
    reflection: &Reflection,
  ) -> Option<(Tile, [i32; 2])> {
    let patch = drawn.patch;
    let cells = [patch.columns, patch.rows].map(u32::from);
    let plan = Plan { cells, cell: [patch.width, patch.height], margin: 0, trim: [0; 4] };
    let figure = self.painter.bake(plan, &drawn.glyphs);
    let at = |[x, y]: [f64; 2]| [matrix[0] * x + matrix[4], matrix[3] * y + matrix[5]];
    let mirror = Mirror {
      floor: at([0.0, reflection.floor])[1],
      squash: living::REFLECT_SQUASH,
      sway: reflection.sway * matrix[0],
      edge: reflection.edge.iter().map(|&point| at(point)).collect(),
    };
    let origin = [pixel(patch.x0), pixel(patch.y0)];
    let (tile, corner) = self.painter.reflect(&figure, origin, &mirror)?;
    Some((tile.faded(reflection.opacity), corner))
  }

  /// The texture of `letter` in the bold monospace font of the cells of `size` pixels, at its
  /// opacity, centred on its x, with the line of its em box that its baseline names at its y, as
  /// `matrix` takes it to the pixels of the window, with the pixel of its top left corner.
  fn letter(&mut self, matrix: [f64; 6], size: f64, letter: &Letter) -> (Tile, [i32; 2]) {
    let painter = &self.painter;
    let key = (letter.character, letter.colour, size.to_bits());
    let (tile, written) = &*self.letters.entry(key).or_insert_with(|| {
      let font = Font { family: Family::Monospace, bold: true };
      let (text, at, anchor) = (letter.character.to_string(), [0.0; 2], Anchor::Top);
      let line = Line { text, at, font, size, colour: letter.colour, anchor };
      writ(painter, &line, size, None)
    });
    let [x, y] = [matrix[0] * letter.at[0] + matrix[4], matrix[3] * letter.at[1] + matrix[5]];
    let top = match letter.baseline {
      Baseline::Middle => y - size / 2.0,
      Baseline::Bottom => y - size,
    };
    let corner = [x - written.width / 2.0 - written.origin[0], top - written.origin[1]];
    (tile.faded(letter.opacity), corner.map(|at| pixel(at.round())))
  }

  /// The texture of `fill` at its opacity, as `matrix` takes it to whole pixels of the window, with
  /// the pixel of its top left corner, or none when it covers no pixel.
  fn fill(&mut self, matrix: [f64; 6], fill: &Fill) -> Option<(Tile, [i32; 2])> {
    let [x, y, width, height] = fill.rect;
    let [left, right] = [x, x + width].map(|at| (matrix[0] * at + matrix[4]).round());
    let [top, bottom] = [y, y + height].map(|at| (matrix[3] * at + matrix[5]).round());
    let size = [whole(right - left), whole(bottom - top)];
    if size.contains(&0) {
      return None;
    }
    let painter = &self.painter;
    let tile = self.fills.entry(fill.colour).or_insert_with(|| {
      let mut picture = Picture::new([1, 1], 1.0, [0.0; 2]);
      picture.fill([0.0, 0.0, 1.0, 1.0], fill.colour);
      painter.picture(&picture)
    });
    Some((tile.stretched(size).faded(fill.opacity), [pixel(left), pixel(top)]))
  }

  /// The textures of the characters of `drawn`, each with the pixel of its top left corner: its
  /// glow under its characters when its look shines.
  fn sprite(&mut self, drawn: &Drawn) -> Vec<(Tile, [i32; 2])> {
    let patch = drawn.patch;
    let (cells, cell) = ([patch.columns, patch.rows].map(u32::from), [patch.width, patch.height]);
    let origin = [pixel(patch.x0), pixel(patch.y0)];
    let Some(colour) = drawn.look.shine else {
      let plan = Plan { cells, cell, margin: 0, trim: [0; 4] };
      return vec![(self.painter.bake(plan, &drawn.glyphs), origin)];
    };
    let sigma = f64::from(patch.height) * drawn.look.shine_size / 2.0;
    let margin = (3.0 * sigma).ceil();
    let plan = Plan { cells, cell, margin: whole(margin), trim: [0; 4] };
    let glyphs = self.painter.bake(plan, &drawn.glyphs);
    let colour = [colour[0] / 255.0, colour[1] / 255.0, colour[2] / 255.0, colour[3]];
    let glow = self.painter.glow(&glyphs, sigma, colour);
    let origin = origin.map(|at| at - pixel(margin));
    vec![(glow, origin), (glyphs, origin)]
  }
}

/// The texture of the text of `line` in a font of `size` pixels, over its black `shadow`, if any,
/// with the text as its font wrote it, and pixels about it that hold its shadow.
fn writ<G: Glyphs + Writing>(
  painter: &Painter<G>,
  line: &Line,
  size: f64,
  shadow: Option<Shadow>,
) -> Writ {
  let mut written = painter.font().write(&line.text, line.font, size);
  if let Some((blur, offset)) = shadow {
    let reach = (1.5 * blur + offset[0].abs().max(offset[1].abs())).ceil();
    written = picture::padded(&written, whole(reach).saturating_sub(PAD));
  }
  let mut picture = Picture::new(written.size, 1.0, [0.0, 0.0]);
  if let Some((blur, [x, y])) = shadow {
    let at = [written.origin[0] + x, written.origin[1] + y];
    picture.shadow(&written, at, blur / 2.0, [0; 3], 1.0);
  }
  picture.text(&written, written.origin, line.colour);
  (painter.picture(&picture), written)
}

impl Layer {
  /// The textures of `parts` in their order, whose units of `scale` pixels start at the pixel
  /// `corner`, each with the pixel of its top left corner. The layer keeps the textures of each
  /// part, and draws again only a part that changes, and each part for a new place. A part that is
  /// one text alone keeps its texture at each place, as [`writ_at`] says, and a part that is one
  /// plain rectangle draws in slices, as [`sliced`] says.
  fn parted<G: Glyphs + Writing>(
    &mut self,
    painter: &Painter<G>,
    parts: Vec<Part>,
    placed: Placed,
  ) -> Vec<(Tile, [i32; 2])> {
    let drawn = self.staged.take().filter(|(drawn, _)| *drawn == placed);
    let mut kept = drawn.map_or_else(Vec::new, |(_, kept)| kept);
    let (mut staged, mut writs, mut tiles): (Vec<Staged>, _, Vec<_>) =
      (Vec::new(), HashMap::new(), Vec::new());
    for part in parts {
      if let [Mark::Text(line)] = part.marks.as_slice() {
        let pen = (line, self.shadow);
        tiles.push(writ_at(painter, pen, placed, (&mut self.writs, &mut writs)));
        continue;
      }
      let at = kept.iter().position(|(drawn, _)| *drawn == part);
      let drawn = at.map_or_else(|| textures(painter, &part, placed), |at| kept.swap_remove(at).1);
      tiles.extend(drawn.iter().cloned());
      staged.push((part, drawn));
    }
    self.writs = writs;
    self.staged = Some((placed, staged));
    tiles
  }
}

/// The texture of `line`, a part of its own of a screen whose units of `scale` pixels start at the
/// pixel `corner`, over the shadow of its layer, if any, with the pixel of its top left corner.
/// The texture holds the text alone, and a text stands at whole pixels, so a text that moves keeps
/// its texture. It is drawn again only when the last frame of its layer, whose texts `last` holds,
/// did not show its text, its font, its size and its colour, and `shown` keeps the texts of this
/// frame.
fn writ_at<G: Glyphs + Writing>(
  painter: &Painter<G>,
  (line, shadow): (&Line, Option<Shadow>),
  (scale, corner): Placed,
  (last, shown): (&mut HashMap<Pen, Writ>, &mut HashMap<Pen, Writ>),
) -> (Tile, [i32; 2]) {
  let size = line.size * scale;
  let key = (line.text.clone(), line.font, size.to_bits(), line.colour);
  let (tile, written) = &*shown.entry(key).or_insert_with_key(|key| {
    last.remove(key).unwrap_or_else(|| writ(painter, line, size, shadow))
  });
  let at = [0, 1].map(|axis| corner[axis] + line.at[axis] * scale);
  (tile.clone(), picture::corner(written, line.top(written, at, size)).map(pixel))
}

/// The textures of `part`, whose units of `scale` pixels start at the pixel `corner`, each with the
/// pixel of its top left corner, in the order of its marks: the slices of each of its first marks
/// that is one plain rectangle or the closed edge of one, as [`sliced`] says, and one texture of
/// the marks after them, if any.
fn textures<G: Glyphs + Writing>(
  painter: &Painter<G>,
  part: &Part,
  placed: Placed,
) -> Vec<(Tile, [i32; 2])> {
  let backs: Vec<_> = part.marks.iter().map_while(|mark| banded(mark, placed)).collect();
  let mut tiles = Vec::new();
  for (mark, banded) in part.marks.iter().zip(backs.iter().copied()) {
    tiles.extend(sliced(painter, std::slice::from_ref(mark), placed, banded));
  }
  if let Some(above @ [_, ..]) = part.marks.get(backs.len()..) {
    tiles.push(marked(painter, above, placed, part.rect));
  }
  tiles
}

/// The texture of `marks` on the rectangle `[x, y, width, height]` of units, whose units of
/// `scale` pixels start at the pixel `corner`, with the pixel of its top left corner.
fn marked<G: Glyphs + Writing>(
  painter: &Painter<G>,
  marks: &[Mark],
  placed: Placed,
  rect: [f64; 4],
) -> (Tile, [i32; 2]) {
  let (left, size) = extent(placed, rect);
  (pictured(painter, marks, placed, left, size), left.map(pixel))
}

/// The textures of `marks`, one plain rectangle or the closed edge of one on `rect`, whose corners
/// lie within `band` pixels of its sides, as [`banded`] says, in nine slices, each with the pixel
/// of its top left corner. The pixels of each column between the corners hold the same colours,
/// and so do the pixels of each row between them, so the processor draws each corner whole, one
/// column of the bands at the top and at the bottom, one row of the bands at the left and at the
/// right, and one pixel of the middle, and the graphics adapter stretches each slice over its band.
fn sliced<G: Glyphs + Writing>(
  painter: &Painter<G>,
  marks: &[Mark],
  placed: Placed,
  (rect, band): ([f64; 4], u32),
) -> Vec<(Tile, [i32; 2])> {
  let (left, size) = extent(placed, rect);
  let bands = |side: u32| [(0, band, band), (band, 1, side - 2 * band), (side - band, band, band)];
  let mut slices = Vec::new();
  for (y, high, tall) in bands(size[1]) {
    for (x, drawn, wide) in bands(size[0]) {
      let at = [left[0] + f64::from(x), left[1] + f64::from(y)];
      let tile = pictured(painter, marks, placed, at, [drawn, high]).stretched([wide, tall]);
      slices.push((tile, at.map(pixel)));
    }
  }
  slices
}

/// The texture of `marks` on `size` pixels from the pixel `left`, whose units of `scale` pixels
/// start at the pixel `corner`.
fn pictured<G: Glyphs + Writing>(
  painter: &Painter<G>,
  marks: &[Mark],
  (scale, corner): Placed,
  left: [f64; 2],
  size: [u32; 2],
) -> Tile {
  let mut picture = Picture::new(size, scale, [corner[0] - left[0], corner[1] - left[1]]);
  picture.marks(marks, painter.font());
  painter.picture(&picture)
}

/// The texture of `block` with the pixel of its top left corner, which `kept` holds while the
/// block stays the same, or none when the block holds no text.
fn kept<G: Glyphs + Writing>(
  painter: &Painter<G>,
  kept: &mut Option<Texts>,
  block: Block,
) -> Option<(Tile, [i32; 2])> {
  if kept.as_ref().is_none_or(|(drawn, _)| *drawn != block) {
    let texture =
      texts(&block, painter.font()).map(|(picture, corner)| (painter.picture(&picture), corner));
    *kept = Some((block, texture));
  }
  kept.as_ref().and_then(|(_, texture)| texture.clone())
}

/// The picture of the texts of `block`, as `writing` draws them, each over its black shadow, with
/// the pixel of its top left corner, or none when it holds no text.
fn texts(block: &Block, writing: &impl Writing) -> Option<(Picture, [i32; 2])> {
  let Block { origin, scale, pieces, shadow } = block;
  let written: Vec<(Written, [f64; 2], [u8; 3])> = pieces
    .iter()
    .map(|piece| {
      let written = writing.write(&piece.text, piece.font, piece.size * scale);
      let [x, y] = [0, 1].map(|axis| origin[axis] + scale * piece.at[axis]);
      let at = [x, y - written.ascent];
      (written, at, piece.colour)
    })
    .collect();
  let offsets = [[0.0; 2], shadow.unwrap_or([0.0; 2])];
  let corners = written.iter().flat_map(|(written, at, _)| {
    offsets
      .map(|offset| [0, 1].map(|axis| (at[axis] + offset[axis] - written.origin[axis]).round()))
      .map(|low| (low, [0, 1].map(|axis| low[axis] + f64::from(written.size[axis]))))
  });
  let (low, high) = corners.reduce(|(low, high), (one, other)| {
    ([0, 1].map(|axis| low[axis].min(one[axis])), [0, 1].map(|axis| high[axis].max(other[axis])))
  })?;
  let size = [0, 1].map(|axis| whole(high[axis] - low[axis]));
  let mut picture = Picture::new(size, 1.0, [0.0, 0.0]);
  for (written, at, colour) in &written {
    let at = [0, 1].map(|axis| at[axis] - low[axis]);
    if let Some(offset) = shadow {
      picture.text(written, [at[0] + offset[0], at[1] + offset[1]], [0; 3]);
    }
    picture.text(written, at, *colour);
  }
  Some((picture, low.map(pixel)))
}

/// The rectangle that `mark` inks and the band of pixels from its sides in which its corners lie,
/// when it is one plain rectangle or the closed edge of one, as [`plain`] says, and its corners
/// leave pixels between them at `placed`, so that its slices draw fewer pixels than it holds.
fn banded(mark: &Mark, placed: Placed) -> Option<([f64; 4], u32)> {
  let (rect, reach) = plain(mark)?;
  let band = whole((reach * placed.0).ceil()) + 2;
  extent(placed, rect).1.iter().all(|&side| side > 2 * band + 1).then_some((rect, band))
}

/// The rectangle that `mark` inks and the reach of its corners from its sides, in units, when it is
/// one plain rectangle or the closed edge of one, of one colour, at an opacity or not: a fill, a
/// rectangle with round corners, or a stroke along its edge, as [`edged`] says.
fn plain(mark: &Mark) -> Option<([f64; 4], f64)> {
  match mark {
    Mark::Fill { rect, .. } => Some((*rect, 0.0)),
    Mark::Round { rect, radius, .. } => Some((*rect, radius.min(rect[2] / 2.0).min(rect[3] / 2.0))),
    Mark::Stroke { segments, width, .. } => edged(segments, *width),
    Mark::Faded { marks, .. } => match marks.as_slice() {
      [one] => plain(one),
      _ => None,
    },
    _ => None,
  }
}

/// The rectangle that a stroke of `width` units along `segments` inks and the reach of its corners
/// from its sides, when the stroke is the closed edge of a rectangle: each end of a segment lies
/// near a corner of the box of the ends, and each segment from one corner to another runs along
/// an axis, so each column between the corners and each row between them hold the same ink. An
/// end lies near a corner when it lies at most as far from the two sides of that corner as the
/// farthest end lies from its own corner. A segment that runs along an axis within a billionth of
/// a unit counts as one, since its ink changes by less than a level of a colour.
fn edged(segments: &[[[f64; 2]; 2]], width: f64) -> Option<([f64; 4], f64)> {
  let ends = segments.iter().flatten();
  let low = [0, 1].map(|axis| ends.clone().map(|end| end[axis]).fold(f64::INFINITY, f64::min));
  let high = [0, 1].map(|axis| ends.clone().map(|end| end[axis]).fold(f64::NEG_INFINITY, f64::max));
  let near =
    |end: &[f64; 2]| [0, 1].map(|axis| (end[axis] - low[axis]).min(high[axis] - end[axis]));
  let reach = ends.flat_map(near).fold(0.0, f64::max);
  let corner = |end: &[f64; 2]| [0, 1].map(|axis| end[axis] - low[axis] <= reach);
  let along = |[from, to]: &[[f64; 2]; 2]| {
    corner(from) == corner(to) || (0..2).any(|axis| (from[axis] - to[axis]).abs() < 1e-9)
  };
  let half = width / 2.0;
  let rect = [low[0] - half, low[1] - half, high[0] - low[0] + width, high[1] - low[1] + width];
  (!segments.is_empty() && segments.iter().all(along)).then_some((rect, reach + width))
}

/// The pixel of the top left corner and the size in pixels of the texture of the rectangle `rect`
/// of units, whose units of `scale` pixels start at the pixel `corner`.
fn extent((scale, corner): Placed, rect: [f64; 4]) -> ([f64; 2], [u32; 2]) {
  let edge = |axis: usize, end: f64| corner[axis] + (rect[axis] + end * rect[axis + 2]) * scale;
  let left = [0, 1].map(|axis| edge(axis, 0.0).floor());
  (left, [0, 1].map(|axis| whole(edge(axis, 1.0).ceil() - left[axis])))
}

/// The advance in units of a text in a font and a size in units, as `writing` measures
/// it at `scale` pixels for each unit.
fn units(writing: &impl Writing, scale: f64) -> impl Fn(&str, Font, f64) -> f64 {
  move |text: &str, font: Font, em: f64| writing.width(text, font, em * scale) / scale
}

#[expect(
  clippy::cast_possible_truncation,
  reason = "a pixel of a patch on the screen is a whole number far under 2^31"
)]
fn pixel(value: f64) -> i32 {
  value as i32
}

#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "a margin is a whole number of pixels from 0, far under 2^32"
)]
fn whole(value: f64) -> u32 {
  value as u32
}

#[cfg(test)]
mod tests {
  use std::collections::{BTreeMap, BTreeSet};

  use arena_protocol::{Declined, Lobby as Listed, Room, RoomId, Said, Settings};
  use arena_sim::clip::Clip;
  use arena_sim::map::{DUSK, FIRST, Map};
  use arena_sim::moves::{Id, Line};
  use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};

  use super::{Layer, Pen, Placed, Pose, Screen, Tile, marked, units};

  /// A map with no solid part, which draws nothing.
  const EMPTY: Map = Map { blocks: &[], ramps: &[], ..FIRST };
  use crate::cells::{Glyph, Look, Patch};
  use crate::chat::{Chat, Talked};
  use crate::creation::Creation;
  use crate::feed::Feed;
  use crate::font::SystemFont;
  use crate::gpu::{Gpu, Halves};
  use crate::hit::Counter;
  use arena_protocol::{Change, MapId, Member, Mode};
  use arena_sim::moves::Id as Player;

  use crate::cells::BACK;
  use crate::halo::Halo;
  use crate::lobby::{Hall, Lobby};
  use crate::login::{self, Login, placed};
  use crate::menu::{Menu, Options, Picked, Quality, Roster};
  use crate::notes::{Letters, Notes, Tally};
  use crate::picture::Mark;
  use crate::play::{Down, Hit, Named, Shown};
  use crate::scores::{Board, Row, Scores};
  use crate::sprites::{self, Drawn, Frame, Sprite};
  use crate::stage::{Part, fit};
  use crate::streak::{self, Image};
  use crate::view::View;
  use arena_sim::moves::{Level, Limits, Team, TeamPoints};

  /// The limits of a room of the default settings.
  const TWENTY: Limits = Limits { kills: 20, score: 200 };

  /// The lobby and the screen that creates a room lie on the dark window with the red glow of the
  /// sign-in screen, which shows through their stage, at two sizes of the window: a corner, the
  /// left edge, the gap between the two panels, a panel over the glow and the bar. The lobby draws
  /// nothing again for a frame with no change.
  #[test]
  fn the_lobby_and_the_screen_that_creates_a_room_lie_on_the_dark_window_with_its_red_glow() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let (lobby, hall, creation) = (Lobby::default(), Hall::default(), Creation::default());
    let mut seen = Vec::new();
    for (size, spots) in [
      ([700, 500], [[0, 0], [0, 250], [350, 293], [207, 269], [340, 23]]),
      ([1400, 2000], [[0, 0], [0, 1000], [700, 1086], [414, 1038], [680, 546]]),
    ] {
      let at = |pixels: &[[u8; 4]], [x, y]: [u32; 2]| pixels[(y * size[0] + x) as usize];
      let pixels = gpu.painted(size, |target| {
        screen.lobby(&lobby, &hall, size, target);
        screen.lobby(&lobby, &hall, size, target);
      });
      seen.push(spots.map(|spot| at(&pixels, spot)));
      let pixels = gpu.painted(size, |target| screen.creation(&creation, &hall, size, target));
      seen.push(spots.map(|spot| at(&pixels, spot)));
    }
    let want = [
      [
        [16, 5, 5, 255],
        [17, 5, 5, 255],
        [33, 8, 8, 255],
        [46, 40, 40, 255],
        [0x22, 0x22, 0x22, 255],
      ],
      [
        [16, 5, 5, 255],
        [24, 6, 6, 255],
        [35, 8, 8, 255],
        [46, 40, 40, 255],
        [0x22, 0x22, 0x22, 255],
      ],
    ];
    assert_eq!(seen, [want[0], want[0], want[1], want[1]]);
  }

  /// A lobby with two rooms, two players and a line of the chat.
  fn hall() -> Hall {
    let room = |id: u64| {
      let settings = Settings { limit: 16, ..Settings::new(format!("Room {id}")) };
      Room { id: RoomId(id), settings, creator: String::new(), players: 1 }
    };
    let mut hall = Hall::default();
    let players = vec!["Ann".to_owned(), "Bob".to_owned()];
    hall.list(Listed { rooms: vec![room(1), room(2)], players });
    hall.hear(vec![Said { name: "Bob".to_owned(), line: "Hello".to_owned() }], false);
    hall
  }

  /// Each part of the lobby but the caret and the back of a row writes at least one text, so the
  /// texts that a frame writes count the parts that it draws again: 18 at first, 6 of them on the
  /// ground and none twice for the mode and the count that the two rows share, then none for a
  /// frame with no change, the field for a key, the button under the pointer, the button that the
  /// pointer left for the back of the row under it, and the new line of the chat. The caret hides
  /// with no drawing. Then 9 new lines fill the chat, and a 10th moves each line up and draws only
  /// itself.
  #[test]
  fn the_lobby_draws_again_only_the_parts_that_change() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let (mut hall, mut lobby, size) = (hall(), Lobby::default(), [700, 500]);
    let written = |screen: &mut Screen<Halves>, lobby: &Lobby, hall: &Hall| {
      gpu.painted(size, |target| screen.lobby(lobby, hall, size, target));
      screen.painter.font().written.take()
    };
    let mut counts = vec![written(&mut screen, &lobby, &hall)];
    counts.push(written(&mut screen, &lobby, &hall));
    lobby.key(&Key::Character("a".into()), true);
    counts.push(written(&mut screen, &lobby, &hall));
    lobby.point(&hall, [400.0, 20.0]);
    counts.push(written(&mut screen, &lobby, &hall));
    lobby.point(&hall, [100.0, 95.0]);
    counts.push(written(&mut screen, &lobby, &hall));
    hall.hear(vec![Said { name: "Bob".to_owned(), line: "Hi".to_owned() }], false);
    counts.push(written(&mut screen, &lobby, &hall));
    for _ in 0..20 {
      lobby.tick();
    }
    counts.push(written(&mut screen, &lobby, &hall));
    hall.hear(lines(1..10), false);
    counts.push(written(&mut screen, &lobby, &hall));
    hall.hear(lines(10..11), false);
    counts.push(written(&mut screen, &lobby, &hall));
    assert_eq!(counts, [18, 0, 1, 1, 1, 1, 0, 9, 1]);
  }

  /// The lines of the chat that Ann says, each its number in `numbers`.
  fn lines(numbers: std::ops::Range<u32>) -> Vec<Said> {
    numbers.map(|number| Said { name: "Ann".to_owned(), line: number.to_string() }).collect()
  }

  /// The parts of a lobby with a key in its field, its caret, a row under the pointer and a full
  /// chat whose lines moved up, each drawn in a texture of its own, over the glow of the window,
  /// stay within 2 in each channel of one picture of all their marks in their order: a part with
  /// an opacity rounds its colours once in its texture and once over the glow.
  #[test]
  fn the_parts_of_the_lobby_show_within_2_of_one_picture_of_their_marks() {
    let gpu = Gpu::held();
    let font = SystemFont::find().expect("the system holds its fonts");
    let mut screen = Screen::new(gpu.painter_of(font));
    let (mut hall, mut lobby, size) = (hall(), Lobby::default(), [700, 500]);
    lobby.key(&Key::Character("a".into()), true);
    lobby.point(&hall, [100.0, 95.0]);
    hall.hear(lines(1..11), false);
    gpu.painted(size, |target| screen.lobby(&lobby, &hall, size, target));
    hall.hear(lines(11..13), false);
    let staged = gpu.painted(size, |target| screen.lobby(&lobby, &hall, size, target));
    let placed = fit(size);
    let parts = lobby.parts(&hall, units(screen.painter.font(), placed.0));
    assert_eq!(far(&gpu, &screen, size, &staged, parts, placed, (login::BACK, 2)), 0);
  }

  fn opened() -> Creation {
    let mut creation = Creation::default();
    creation.press([200.0, 115.0]);
    creation.release([200.0, 115.0]);
    creation
  }

  /// An event of the screen that creates a room, of the server or of the window.
  type Event = fn(&mut Creation, &mut Hall, &mut [u32; 2]);

  /// The events that the test of the parts that the screen that creates a room draws again plays,
  /// in their order.
  fn events() -> [Event; 23] {
    let blink: Event = |creation, _, _| (0..20).for_each(|_| creation.tick());
    [
      |_, _, _| {},
      |creation, _, _| {
        creation.key(&Key::Character("a".into()), true);
      },
      blink,
      blink,
      |creation, _, _| creation.point([428.95, 28.0]),
      |creation, _, _| creation.point([601.95, 28.0]),
      |creation, _, _| creation.point([205.0, 115.0]),
      |creation, _, _| creation.point([205.0, 151.0]),
      |creation, _, _| creation.point([205.0, 187.0]),
      |creation, _, _| creation.point([575.0, 115.0]),
      |creation, _, _| creation.point([575.0, 151.0]),
      |creation, _, _| creation.point([205.0, 115.0]),
      |creation, _, _| creation.press([205.0, 115.0]),
      |creation, _, _| {
        creation.release([205.0, 115.0]);
      },
      |creation, _, _| creation.point([205.0, 150.0]),
      |creation, _, _| {
        creation.press([205.0, 150.0]);
        creation.release([205.0, 150.0]);
      },
      |creation, _, _| {
        creation.press([575.0, 115.0]);
        creation.release([575.0, 115.0]);
      },
      |creation, _, _| creation.point([575.0, 177.0]),
      |creation, _, _| {
        creation.press([575.0, 177.0]);
        creation.release([575.0, 177.0]);
      },
      |creation, _, _| creation.refuse(Declined::Full),
      |_, hall, _| {
        let settings = Settings::new("Room 3".to_owned());
        let room = Room { id: RoomId(3), settings, creator: String::new(), players: 2 };
        hall.list(Listed { rooms: vec![room], players: Vec::new() });
      },
      |_, _, size| *size = [2878, 1800],
      |_, _, _| {},
    ]
  }

  /// The parts, the texts alone and the figures that `draw` draws again on `screen`, as its layers
  /// keep them, with the pixels of their textures. A layer that `draw` draws at a new place draws
  /// each of its parts again.
  fn redrawn(screen: &mut Screen<Halves>, draw: impl FnOnce(&mut Screen<Halves>)) -> (usize, u32) {
    fn layers(screen: &Screen<Halves>) -> [&Layer; 6] {
      [&screen.stage, &screen.board, &screen.button, &screen.line, &screen.talk, &screen.field]
    }
    let before: Vec<(Option<Placed>, Vec<Part>, Vec<Pen>)> = layers(screen)
      .into_iter()
      .map(|layer| {
        let staged = layer.staged.iter().flat_map(|(_, staged)| staged);
        let parts = staged.map(|(part, _)| part.clone()).collect();
        let placed = layer.staged.as_ref().map(|(placed, _)| *placed);
        (placed, parts, layer.writs.keys().cloned().collect())
      })
      .collect();
    let poses: Vec<Pose> = screen.figures.iter().map(|(pose, _)| *pose).collect();
    let noted: Vec<Letters> = screen.notes.iter().map(|inked| inked.letters.clone()).collect();
    draw(screen);
    let mut drawn: Vec<u32> = Vec::new();
    for (layer, (placed, mut parts, pens)) in layers(screen).into_iter().zip(before) {
      let Some((now, staged)) = &layer.staged else { continue };
      if placed != Some(*now) {
        parts.clear();
      }
      for (part, tiles) in staged {
        let at = parts.iter().position(|one| one == part);
        if at.map(|at| parts.swap_remove(at)).is_none() {
          drawn.push(tiles.iter().map(|(tile, _)| tile.pixels()).sum());
        }
      }
      let writs = layer.writs.iter().filter(|(pen, _)| !pens.contains(pen));
      drawn.extend(writs.map(|(_, (tile, _))| tile.pixels()));
    }
    let figures = screen.figures.iter().filter(|(pose, _)| !poses.contains(pose));
    drawn.extend(figures.map(|(_, (tile, _))| tile.pixels()));
    let fresh = screen.notes.iter().filter(|inked| !noted.contains(&inked.letters));
    drawn.extend(
      fresh.map(|inked| inked.text.0.pixels() + inked.bar.iter().map(Tile::pixels).sum::<u32>()),
    );
    (drawn.len(), drawn.iter().sum())
  }

  /// Each event of the screen that creates a room, at the scale 3.42 of a window of 1440 by 900
  /// points at a density of 2, draws again only the parts that it changes, as the parts and the
  /// texts alone that the screen keeps count them, each with the pixels of its textures, which the
  /// slices of its plain rectangles and of their edges keep small: 27 parts and 7 texts at first,
  /// two rows sharing their mode, then none for a frame with no change; the
  /// text of the field, its caret and the name in the row of the room of the player for a key;
  /// none when the caret blinks off and the caret when it blinks on; START when the pointer comes
  /// over it, START and Cancel when it moves to Cancel, then the edge of a list and the part that
  /// the pointer left for each list that the pointer comes over, Map the last; the edge of Players
  /// and the edge of Map when the pointer comes over Players, and the edge of Players when it
  /// presses it; the back, the frame and the 7 rows of the values when the list opens; the
  /// two rows that the light leaves and takes; the edge and the value of the list, the count of the
  /// row and the summary for a new value; the edge of Mode, the back, the frame and the 5 rows of
  /// the modes when that list opens; the two rows that the light leaves and takes; the edge and the
  /// value of Mode, the rule, the code of the row and the summary for a new mode, with the label,
  /// the back and the value of the list of the limit, which holds "None" in that mode; the
  /// refusal; the name and the count of the new room of the server; each part but the texts, which
  /// move, for a new size of the window; and none for a frame with no change.
  #[test]
  fn each_event_of_the_screen_that_creates_a_room_draws_again_only_the_parts_that_it_changes() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let (mut creation, mut hall, mut size) = (Creation::default(), hall(), [2880, 1800]);
    let mut counts = Vec::new();
    for event in [(|_, _, _| {}) as Event].into_iter().chain(events()) {
      event(&mut creation, &mut hall, &mut size);
      counts.push(redrawn(&mut screen, |screen| {
        gpu.painted(size, |target| screen.creation(&creation, &hall, size, target));
      }));
    }
    let (parts, pixels): (Vec<usize>, Vec<u32>) = counts.into_iter().unzip();
    assert_eq!(parts, [34, 0, 3, 0, 1, 1, 2, 2, 2, 2, 2, 2, 2, 1, 9, 2, 4, 8, 2, 8, 1, 2, 27, 0]);
    assert_eq!(
      pixels,
      [
        5_441_753, 0, 234_314, 0, 260, 49_500, 90_312, 42_181, 2_458, 2_458, 2_458, 2_458, 2_458,
        1_369, 282_722, 70_982, 34_007, 284_648, 95_950, 120_006, 81, 110_049, 5_441_238, 0
      ]
    );
  }

  /// The players of a room and the options of the player, for the menu.
  struct Seat {
    players: Vec<Member>,
    me: u32,
    /// The role that the player asks for his fighter.
    role: u8,
    /// The team of the next rise of his fighter, in a mode of teams.
    team: Option<Team>,
    mode: Mode,
    options: Options,
    size: [u32; 2],
  }

  /// An event of the menu, of the server or of the window.
  type Felt = fn(&mut Menu, &mut Seat);

  fn roster(room: &Seat) -> Roster<'_> {
    Roster {
      me: Player(room.me),
      players: &room.players,
      role: room.role,
      team: room.team,
      mode: room.mode,
      limits: Settings::new(String::new()).limits(),
      map: FIRST,
    }
  }

  /// The events that the test of the parts that the menu draws again plays first, in their order.
  fn felt() -> [Felt; 22] {
    [
      |_, _| {},
      |menu, room| menu.point([400.0, 25.0], roster(room)),
      |menu, room| menu.press([400.0, 25.0], roster(room)),
      |menu, room| menu.point([600.0, 25.0], roster(room)),
      |menu, room| {
        let mut options = room.options;
        menu.release([600.0, 25.0], roster(room), &mut options);
      },
      |menu, room| menu.point([35.0, 255.0], roster(room)),
      |menu, room| {
        let mut options = room.options;
        menu.press([35.0, 255.0], roster(room));
        menu.release([35.0, 255.0], roster(room), &mut options);
        room.options = options;
      },
      |menu, room| menu.point([100.0, 260.0], roster(room)),
      |menu, room| menu.press([100.0, 260.0], roster(room)),
      |menu, room| menu.point([110.0, 260.0], roster(room)),
      |menu, room| {
        let mut options = room.options;
        menu.release([110.0, 260.0], roster(room), &mut options);
        room.options = options;
      },
      |menu, room| menu.point([300.0, 150.0], roster(room)),
      |menu, room| {
        let mut options = room.options;
        menu.press([300.0, 150.0], roster(room));
        menu.release([300.0, 150.0], roster(room), &mut options);
        room.options = options;
      },
      |menu, room| menu.point([600.0, 95.0], roster(room)),
      |_, room| room.me = 1,
      |menu, room| {
        let mut options = room.options;
        menu.press([600.0, 205.0], roster(room));
        menu.release([600.0, 205.0], roster(room), &mut options);
        room.options = options;
      },
      |menu, _| (0..101).for_each(|_| menu.tick()),
      |menu, room| menu.point([160.0, 112.0], roster(room)),
      |menu, room| {
        let mut options = room.options;
        menu.press([160.0, 112.0], roster(room));
        let picked = menu.release([160.0, 112.0], roster(room), &mut options);
        assert_eq!(picked, Some(Picked::Role(2)));
        room.role = 2;
      },
      |menu, room| menu.point([52.0, 112.0], roster(room)),
      |menu, room| menu.point([5.0, 5.0], roster(room)),
      |menu, room| menu.step(room.role, 0.025),
    ]
  }

  /// The events that the test of the parts that the menu draws again plays after [`felt`], in
  /// their order.
  fn then() -> [Felt; 21] {
    [
      |menu, room| menu.point([106.0, 112.0], roster(room)),
      |menu, room| menu.point([214.0, 112.0], roster(room)),
      |menu, room| menu.point([200.0, 260.0], roster(room)),
      |menu, room| menu.press([200.0, 260.0], roster(room)),
      |menu, room| menu.point([230.0, 260.0], roster(room)),
      |menu, room| {
        let mut options = room.options;
        menu.release([230.0, 260.0], roster(room), &mut options);
        room.options = options;
      },
      |_, room| room.me = 0,
      |menu, room| menu.point([300.0, 125.0], roster(room)),
      |menu, room| menu.point([300.0, 175.0], roster(room)),
      |menu, room| menu.point([400.0, 207.0], roster(room)),
      |menu, room| menu.point([600.0, 207.0], roster(room)),
      |menu, room| menu.point([400.0, 241.0], roster(room)),
      |menu, room| {
        let mut options = room.options;
        menu.press([400.0, 241.0], roster(room));
        menu.release([400.0, 241.0], roster(room), &mut options);
      },
      |menu, room| menu.point([400.0, 285.0], roster(room)),
      |menu, _| {
        menu.key(PhysicalKey::Code(KeyCode::ArrowDown), &Key::Named(NamedKey::ArrowDown));
      },
      |menu, room| {
        let mut options = room.options;
        menu.press([400.0, 285.0], roster(room));
        menu.release([400.0, 285.0], roster(room), &mut options);
      },
      |menu, room| menu.point([600.0, 241.0], roster(room)),
      |menu, room| menu.press([600.0, 241.0], roster(room)),
      |menu, _| *menu = Menu::default(),
      |_, room| room.size = [2878, 1800],
      |_, _| {},
    ]
  }

  /// The room of the creator Name with Cible 1, Cible 2 and Cible 3.
  fn four() -> Seat {
    let names = ["Name", "Cible 1", "Cible 2", "Cible 3"];
    let players =
      names.iter().zip(0..).map(|(name, id)| Member { id: Player(id), name: (*name).to_owned() });
    let (options, size) = (Options::default(), [2880, 1800]);
    let (team, mode) = (None, Mode::DeathMatch);
    Seat { players: players.collect(), me: 0, role: 1, team, mode, options, size }
  }

  /// Each event of the menu, at the scale 3.42 of a window of 1440 by 900 points at a density of 2,
  /// draws again only the parts that it changes, as the parts, the texts alone and the figures of
  /// the cards that the screen keeps count them, each with the pixels of its textures, which a part
  /// draws in slices for each of its first marks that is a plain rectangle or the edge of one, as
  /// the veil, the bar, the panels, the cards, the rows, their edges and the box of the help do:
  /// each part and each figure at first, then none for a frame with no change; CONTINUE over and
  /// down; CONTINUE and Exit when the pointer moves to Exit, and none when it lets go out of the
  /// press; Exit and the button of the sound when the pointer comes over it; the button of the
  /// sound and the thumb of the volume for a mute; the button of the sound and the thumb when the
  /// pointer comes over the slider, the thumb for the press and for each step of the drag, and the
  /// button of the sound when the drag lets go, since its speaker loses its cross; the thumb and
  /// the row under the pointer; the two rows whose choice changes and Kick, which turns live; Kick
  /// over; each part of the room, with the row of the limit, when the player is no more its
  /// creator, at 45 percent; the note;
  /// the note as it fades; the card of the warrior under the pointer, with its number, its figure
  /// in full light, and the mark and the texts of the box, which shows its powers; the cards of the
  /// ninja and of the warrior, with their numbers and their names, the figure of the ninja at 40
  /// percent, and the mark of the box when the warrior is chosen; the two cards, the number and the
  /// eye of the spectator, the mark and the texts of the box when the pointer moves to the
  /// spectator, and these parts again when it leaves the cards; the figure of the warrior alone, in
  /// its card, for a step of the world; the card, the number, the figure and the box of the ninja,
  /// then of the mage, as the pointer comes over each, and the parts of the mage again, with the
  /// thumb of the quality, as it moves to that slider; the thumb for the press and for the drag,
  /// and the three figures when the drag lets go at the value that it sets, since they draw at the
  /// quality of the graphics; each part of the room when the
  /// player is its creator again; the back of each row that the pointer comes over or leaves, and
  /// the edge of the list of the map, with the back of the row that the pointer leaves; Change map
  /// and the edge of the list of the map as the pointer comes over Change map, and Change map and
  /// the edge of the list of the modes as it moves to that list; the edge, the
  /// back, the frame and the 5 rows of the modes when the list opens; the two rows that the light
  /// leaves and takes, for the pointer and for an arrow; the edge and the value of the list for a
  /// new mode; Change mode over and down; the figure of the warrior, Change mode, the value of the
  /// list of the modes, Kick and the backs of the two rows whose choice goes back to the first row
  /// when Escape closes the menu and opens it again; each part and each figure but the texts for a
  /// new size of the window; and none for a frame with no change.
  #[test]
  fn each_event_of_the_menu_draws_again_only_the_parts_that_it_changes() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let (mut menu, mut room) = (Menu::default(), four());
    let mut counts = Vec::new();
    for event in [(|_, _| {}) as Felt].into_iter().chain(felt()).chain(then()) {
      event(&mut menu, &mut room);
      let (size, shown) = (room.size, Shown::default());
      let view = View::new(&EMPTY, size);
      counts.push(redrawn(&mut screen, |screen| {
        gpu.painted(size, |target| {
          screen.menu(&view, &shown, &menu, (roster(&room), room.options), target);
        });
      }));
    }
    let (parts, pixels): (Vec<usize>, Vec<u32>) = counts.into_iter().unzip();
    assert_eq!(
      parts,
      [
        120, 0, 1, 1, 2, 0, 2, 2, 2, 1, 1, 1, 2, 3, 1, 25, 1, 1, 10, 7, 9, 12, 1, 10, 12, 12, 1, 1,
        3, 25, 2, 2, 2, 2, 2, 8, 2, 2, 2, 1, 1, 6, 73, 0
      ]
    );
    assert_eq!(
      pixels,
      [
        907_689, 0, 49_500, 49_500, 90_312, 0, 45_068, 5_481, 5_481, 1_225, 1_225, 4_256, 1_954,
        32_707, 30_160, 596_906, 103_298, 103_298, 66_533, 44_932, 45_175, 66_776, 36_300, 40_974,
        81_412, 67_839, 1_225, 1_225, 108_900, 485_088, 1_954, 1_458, 2_098, 29_741, 30_021,
        343_707, 115_142, 58_066, 57_861, 28_652, 28_652, 154_431, 929_441, 0
      ]
    );
  }

  /// The events of the button of the team, in their order.
  fn teamed() -> [Felt; 7] {
    [
      |_, room| (room.mode, room.team) = (Mode::TeamDeathMatch, Some(Team::Blue)),
      |menu, room| menu.point([270.0, 28.0], roster(room)),
      |menu, room| menu.press([270.0, 28.0], roster(room)),
      |menu, room| {
        let mut options = room.options;
        let picked = menu.release([270.0, 28.0], roster(room), &mut options);
        assert_eq!(picked, Some(Picked::Team(Team::Red)));
        room.team = Some(Team::Red);
      },
      |menu, room| menu.point([5.0, 5.0], roster(room)),
      |_, room| (room.mode, room.team) = (Mode::LastManStanding, None),
      |_, _| {},
    ]
  }

  /// Each event of the button of the team draws again only the parts that it changes: the hint,
  /// the button and the values of the lists of the mode and of the limit when the mode of the room
  /// becomes a mode of teams; the button alone when the pointer comes over it, presses it, asks
  /// the other team with a click and leaves it; the hint, its arrow, the value of the list of the
  /// modes, and the head, the three parts of the list and the button of the limit, which turn dead,
  /// when the mode becomes a mode with no team and no limit; and none for a frame with no change.
  #[test]
  fn each_event_of_the_button_of_the_team_draws_again_only_its_parts() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let (mut menu, mut room) = (Menu::default(), four());
    let mut counts = Vec::new();
    for event in [(|_, _| {}) as Felt].into_iter().chain(teamed()) {
      event(&mut menu, &mut room);
      let (size, shown) = (room.size, Shown::default());
      let view = View::new(&EMPTY, size);
      counts.push(redrawn(&mut screen, |screen| {
        gpu.painted(size, |target| {
          screen.menu(&view, &shown, &menu, (roster(&room), room.options), target);
        });
      }));
    }
    let (parts, pixels): (Vec<usize>, Vec<u32>) = counts.into_iter().unzip();
    assert_eq!(parts, [120, 4, 1, 1, 1, 1, 8, 0]);
    assert_eq!(pixels, [907_689, 148_268, 33_896, 33_896, 33_896, 33_896, 213_277, 0]);
  }

  /// The events of the room panel of the menu of its creator, in their order.
  fn ruled() -> [Felt; 21] {
    fn click(menu: &mut Menu, room: &Seat, at: [f64; 2]) {
      let mut options = room.options;
      menu.press(at, roster(room));
      menu.release(at, roster(room), &mut options);
    }
    [
      |menu, room| click(menu, room, [300.0, 150.0]),
      |menu, room| menu.point([600.0, 95.0], roster(room)),
      |menu, room| menu.press([600.0, 95.0], roster(room)),
      |menu, room| {
        let mut options = room.options;
        menu.release([600.0, 95.0], roster(room), &mut options);
      },
      |_, room| {
        room.players.remove(2);
      },
      |menu, _| menu.refuse(Declined::Absent),
      |menu, _| (0..120).for_each(|_| menu.tick()),
      |menu, room| menu.point([600.0, 205.0], roster(room)),
      |menu, room| menu.press([600.0, 205.0], roster(room)),
      |menu, room| {
        let mut options = room.options;
        let picked = menu.release([600.0, 205.0], roster(room), &mut options);
        assert_eq!(picked, Some(Picked::Change(Change::Map(MapId(0)))));
      },
      |menu, room| menu.point([600.0, 240.0], roster(room)),
      |menu, room| menu.press([600.0, 240.0], roster(room)),
      |menu, room| {
        let mut options = room.options;
        let picked = menu.release([600.0, 240.0], roster(room), &mut options);
        assert_eq!(picked, Some(Picked::Change(Change::Mode(Mode::DeathMatch))));
      },
      |menu, room| menu.point([400.0, 275.0], roster(room)),
      |menu, room| click(menu, room, [400.0, 275.0]),
      |menu, room| menu.point([400.0, 376.0], roster(room)),
      |menu, room| click(menu, room, [400.0, 376.0]),
      |menu, room| menu.point([600.0, 275.0], roster(room)),
      |menu, room| menu.press([600.0, 275.0], roster(room)),
      |menu, room| {
        let mut options = room.options;
        let picked = menu.release([600.0, 275.0], roster(room), &mut options);
        assert_eq!(picked, Some(Picked::Change(Change::Kills(80))));
      },
      |_, _| {},
    ]
  }

  /// Each event of the room panel of the menu, at the scale 3.42 of a window of 1440 by 900 points
  /// at a density of 2, draws again only the parts that it changes, as the parts and the texts
  /// alone that the screen keeps count them, each with the pixels of its textures: each part at
  /// first; the row that the choice leaves, the row that it takes and Kick, which turns live; Kick
  /// over; Kick down; Kick over when the kick goes to the server; the back of the first row, which
  /// the choice takes again, the back of the row that the kicked player left to the next one, and
  /// Kick, which turns dead on the row of the player, when the roster drops the kicked player; the
  /// note of the refusal; none when the note ends; Change map when the pointer comes over it, when
  /// it presses it and when its click goes to the server; Change map and Change mode when the
  /// pointer moves to Change mode; Change mode for its press and for its click; Change mode and
  /// the edge of the list of the limit when the pointer moves to that list; the edge, the back, the
  /// frame and the 6 rows of the limits when the list opens; the two rows that the light leaves and
  /// takes; the edge and the value of the list for a new limit; Change limit over, down and when
  /// its click goes to the server; and none for a frame with no change.
  #[test]
  fn each_event_of_the_room_panel_of_the_menu_draws_again_only_the_parts_that_it_changes() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let (mut menu, mut room) = (Menu::default(), four());
    let mut counts = Vec::new();
    for event in [(|_, _| {}) as Felt].into_iter().chain(ruled()) {
      event(&mut menu, &mut room);
      let (size, shown) = (room.size, Shown::default());
      let view = View::new(&EMPTY, size);
      counts.push(redrawn(&mut screen, |screen| {
        gpu.painted(size, |target| {
          screen.menu(&view, &shown, &menu, (roster(&room), room.options), target);
        });
      }));
    }
    let (parts, pixels): (Vec<usize>, Vec<u32>) = counts.into_iter().unzip();
    assert_eq!(parts, [120, 3, 1, 1, 1, 3, 1, 0, 1, 1, 1, 2, 1, 1, 2, 9, 2, 2, 1, 1, 1, 0]);
    assert_eq!(
      pixels,
      [
        907_689, 32_707, 30_160, 30_160, 30_160, 32_707, 103_298, 0, 28_652, 28_652, 28_652,
        57_304, 28_652, 28_652, 30_021, 399_264, 115_142, 58_608, 29_029, 29_029, 29_029, 0
      ]
    );
  }

  /// The parts of the menu of a guest with the note, the button of the sound under the pointer and
  /// the volume dragged, on a target whose stage starts between two pixels, stay within 2 in each
  /// channel of one picture of all their marks in their order over the back of the world: a part
  /// over the translucent veil of the ground rounds its channels once more than one picture does.
  #[test]
  fn the_parts_of_the_menu_show_within_2_of_one_picture_of_their_marks() {
    let gpu = Gpu::held();
    let font = SystemFont::find().expect("the system holds its fonts");
    let mut screen = Screen::new(gpu.painter_of(font));
    let (mut menu, mut room) = (Menu::default(), four());
    room.me = 1;
    room.size = [1013, 677];
    menu.press([600.0, 205.0], roster(&room));
    let mut options = room.options;
    menu.release([600.0, 205.0], roster(&room), &mut options);
    menu.press([100.0, 260.0], roster(&room));
    menu.point([90.0, 300.0], roster(&room));
    let (size, shown, view) = (room.size, Shown::default(), View::new(&EMPTY, room.size));
    let staged = gpu
      .painted(size, |target| screen.menu(&view, &shown, &menu, (roster(&room), options), target));
    let placed = fit(size);
    let parts =
      menu.parts(roster(&room), options, placed.0, units(screen.painter.font(), placed.0));
    assert_eq!(far(&gpu, &screen, size, &staged, parts, placed, (BACK, 2)), 0);
  }

  /// The parts of the screen that creates a room with an open list, a refusal and START under
  /// the pointer, on a target whose stage starts between two pixels, over the glow of the window,
  /// stay within 2 in each channel of one picture of all their marks in their order, as the parts
  /// of the lobby do.
  #[test]
  fn the_parts_of_the_screen_that_creates_a_room_show_within_2_of_one_picture_of_their_marks() {
    let gpu = Gpu::held();
    let font = SystemFont::find().expect("the system holds its fonts");
    let mut screen = Screen::new(gpu.painter_of(font));
    let (hall, size) = (hall(), [1013, 677]);
    let mut creation = opened();
    creation.point([200.0, 200.0]);
    creation.refuse(Declined::Full);
    creation.point([428.95, 28.0]);
    let staged = gpu.painted(size, |target| screen.creation(&creation, &hall, size, target));
    let placed = fit(size);
    let parts = creation.parts(&hall, placed.0, units(screen.painter.font(), placed.0));
    assert_eq!(far(&gpu, &screen, size, &staged, parts, placed, (login::BACK, 2)), 0);
  }

  /// The pixels of `staged`, which `screen` drew from `parts` at `placed` on a target of `size`
  /// pixels, that differ by more than `most` in a channel from one picture of all the marks of the
  /// parts in their order over `back`, the glow of the window and the textures under the form of
  /// a sign-in screen, if any, on the rectangle that holds each part.
  fn far(
    gpu: &Gpu,
    screen: &Screen<SystemFont>,
    size: [u32; 2],
    staged: &[[u8; 4]],
    parts: Vec<Part>,
    placed: Placed,
    (back, most): ([u8; 3], u8),
  ) -> usize {
    let ends = |part: &Part| {
      let [x, y, w, h] = part.rect;
      [x, y, x + w, y + h]
    };
    let [x, y, right, bottom] = parts.iter().map(ends).fold(ends(&parts[0]), |all, one| {
      [all[0].min(one[0]), all[1].min(one[1]), all[2].max(one[2]), all[3].max(one[3])]
    });
    let rect = [x, y, right - x, bottom - y];
    let marks: Vec<Mark> = parts.into_iter().flat_map(|part| part.marks).collect();
    let (tile, corner) = marked(&screen.painter, &marks, placed, rect);
    let glow = screen.glow.iter().map(|(_, tile)| (tile, [0, 0]));
    let logo = screen.backdrop.iter().flat_map(|(_, tiles)| tiles).map(|(tile, at)| (tile, *at));
    let mut tiles: Vec<(&Tile, [i32; 2])> = glow.chain(logo).collect();
    tiles.push((&tile, corner));
    tiles.extend(screen.figures.iter().map(|(_, (figure, at))| (figure, *at)));
    let one = gpu.painted(size, |target| screen.painter.paint(target, size, back, &tiles));
    let far =
      |(part, one): (&[u8; 4], &[u8; 4])| part.iter().zip(one).any(|(a, b)| a.abs_diff(*b) > most);
    staged.iter().zip(&one).filter(|&pair| far(pair)).count()
  }

  /// The label, the text of the field and the button of the sign-in form each write one text, and
  /// so does each line of a fault, so the texts that a frame writes count the parts that it draws
  /// again: 3 at first, then none for a frame with no change, the text of the field for a key, the
  /// button under the pointer, the line of a fault but not the field that turns red, and none for
  /// the blink of the caret.
  #[test]
  fn the_sign_in_box_draws_again_only_the_parts_that_change() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let (mut login, size) = (Login::new("Hello"), [700, 500]);
    let written = |screen: &mut Screen<Halves>, login: &Login| {
      gpu.painted(size, |target| screen.login(login, size, target));
      screen.painter.font().written.take()
    };
    let mut counts = vec![written(&mut screen, &login)];
    counts.push(written(&mut screen, &login));
    login.key(&Key::Character("a".into()), true);
    counts.push(written(&mut screen, &login));
    login.point([144.0, 60.0]);
    counts.push(written(&mut screen, &login));
    login.key(&Key::Character("_".into()), true);
    counts.push(written(&mut screen, &login));
    for _ in 0..20 {
      login.tick();
    }
    counts.push(written(&mut screen, &login));
    assert_eq!(counts, [3, 0, 1, 1, 1, 0]);
  }

  /// The parts of a sign-in form with a fault, its caret and the button under the pointer, on a
  /// target whose form starts between two pixels, over the glow of the window and the logo, stay
  /// within 2 in each channel of one picture of all their marks in their order: the glow of the
  /// button lies in a texture of its own over the parts under it, and each texture rounds its
  /// colours once.
  #[test]
  fn the_parts_of_the_sign_in_form_show_within_2_of_one_picture_of_their_marks() {
    let gpu = Gpu::held();
    let font = SystemFont::find().expect("the system holds its fonts");
    let mut screen = Screen::new(gpu.painter_of(font));
    let (mut login, size) = (Login::new("Hello"), [1013, 677]);
    login.key(&Key::Character("_".into()), true);
    login.point([144.0, 60.0]);
    let staged = gpu.painted(size, |target| screen.login(&login, size, target));
    let placed = placed(size);
    let parts = login.parts(placed.0, units(screen.painter.font(), placed.0));
    assert_eq!(far(&gpu, &screen, size, &staged, parts, placed, (login::BACK, 2)), 0);
  }

  /// The texture of the name of a fighter stays while its text and its size stay. The frames write
  /// the name at first, nothing for the same name at another place and opacity, the name at a new
  /// size, a new name beside it, and the name at its first size, which the last frame did not show.
  #[test]
  fn the_name_of_a_fighter_is_written_again_only_for_a_new_text_or_size() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let view = View::new(&EMPTY, [80, 50]);
    let named =
      |name: &str, size| Named { name: name.to_owned(), at: [40.0, 20.0], size, opacity: 1.0 };
    let frames = [
      vec![named("A", 12.0)],
      vec![Named { at: [30.0, 10.0], opacity: 0.5, ..named("A", 12.0) }],
      vec![named("A", 24.0)],
      vec![named("A", 24.0), named("B", 24.0)],
      vec![named("A", 12.0)],
    ];
    let mut counts = Vec::new();
    for names in frames {
      let shown = Shown { names, ..Shown::default() };
      gpu.painted([80, 50], |target| screen.draw(&view, &shown, target));
      counts.push(screen.painter.font().written.take());
    }
    assert_eq!(counts, [1, 0, 1, 1, 1]);
  }

  /// The sign-in screen lies on a dark window whose red glow fades from the middle of the stage at
  /// 35 percent of its height to the corners, with the logo and the form over it, at two sizes of
  /// the window: a corner, the left edge, the middle of the glow under the halo, the inside of the
  /// field and a drop of the logo.
  #[test]
  fn the_sign_in_screen_lies_on_a_dark_window_with_a_red_glow() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let login = Login::new("Hello");
    let mut seen = Vec::new();
    for (size, spots) in [
      ([700, 500], [[0, 0], [0, 250], [350, 120], [422, 310], [326, 210]]),
      ([1400, 2000], [[0, 0], [0, 1000], [700, 700], [844, 1120], [652, 921]]),
    ] {
      let pixels = gpu.painted(size, |target| screen.login(&login, size, target));
      seen.push(spots.map(|[x, y]| pixels[(y * size[0] + x) as usize]));
    }
    let want = [
      [
        [16, 5, 5, 255],
        [17, 5, 5, 255],
        [47, 9, 9, 255],
        [0x22, 0x22, 0x22, 255],
        [0xe3, 2, 2, 255],
      ],
      [
        [16, 5, 5, 255],
        [24, 6, 6, 255],
        [44, 8, 8, 255],
        [0x22, 0x22, 0x22, 255],
        [0xe3, 2, 2, 255],
      ],
    ];
    assert_eq!(seen, want);
  }

  #[test]
  fn the_name_of_a_fighter_shows_white_with_a_black_glow_centred_on_its_place_under_the_pointer() {
    const BACK: [u8; 4] = [43, 47, 58, 255];
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let view = View::new(&EMPTY, [80, 50]);
    let named = Named { name: "A".to_owned(), at: [40.0, 20.0], size: 12.0, opacity: 1.0 };
    let mut shown = Shown { names: vec![named], ..Shown::default() };
    let pixels = gpu.painted([80, 50], |target| screen.draw(&view, &shown, target));
    let at = |pixels: &[[u8; 4]], x: usize, y: usize| pixels[y * 80 + x];
    assert_eq!(at(&pixels, 37, 20), [255, 255, 255, 255]);
    let glow = at(&pixels, 38, 20);
    assert!(glow[0] < BACK[0] && glow[2] < BACK[2], "{glow:?}");
    assert_eq!(at(&pixels, 60, 40), BACK);
    let glyph = Glyph {
      column: 0,
      row: 0,
      level: 9,
      ink: [255, 0, 0],
      fill: [0; 3],
      opacity: 1.0,
      fill_opacity: 0.0,
    };
    let patch = Patch { x0: 36.0, y0: 16.0, columns: 1, rows: 1, width: 8, height: 8, points: 4 };
    shown.pointer = Some(Drawn { patch, glyphs: vec![glyph], look: Look::PLAIN });
    let pixels = gpu.painted([80, 50], |target| screen.draw(&view, &shown, target));
    assert_eq!(at(&pixels, 37, 20), [255, 0, 0, 255]);
    shown.pointer = None;
    shown.names[0].opacity = 0.5;
    let pixels = gpu.painted([80, 50], |target| screen.draw(&view, &shown, target));
    let half = at(&pixels, 37, 20);
    assert!((148..=150).contains(&half[0]) && (150..=152).contains(&half[1]), "{half:?}");
  }

  /// A view of 700 by 500 with the screen of a death: the back shows through the clear middle of
  /// the veil, the veil is opaque near the corners, and each text shows in white at its place, the
  /// name of the killer with a shadow and the word of the corner with none.
  #[test]
  fn the_screen_of_a_death_covers_the_view_with_the_veil_and_its_texts() {
    const BACK: [u8; 4] = [43, 47, 58, 255];
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let view = View::new(&EMPTY, [700, 500]);
    let down = Some(Down { killer: Some("A".to_owned()) });
    let shown = Shown { down, ..Shown::default() };
    let pixels = gpu.painted([700, 500], |target| screen.draw(&view, &shown, target));
    let at = |x: usize, y: usize| pixels[y * 700 + x];
    assert_eq!([at(350, 250), at(5, 5)], [BACK, [143, 1, 1, 255]]);
    assert_eq!([at(336, 73), at(181, 68), at(334, 15)], [[255; 4]; 3]);
    let veiled = Shown { veil: 1.0, ..Shown::default() };
    let veil = gpu.painted([700, 500], |target| screen.draw(&view, &veiled, target));
    let (shade, under) = (at(337, 73), veil[73 * 700 + 337]);
    assert!(shade[0] < under[0] && shade[2] < under[2], "{shade:?} over {under:?}");
    assert_eq!(at(335, 15), veil[15 * 700 + 335]);
    let alone = Shown { down: Some(Down { killer: None }), ..Shown::default() };
    let pixels = gpu.painted([700, 500], |target| screen.draw(&view, &alone, target));
    assert_eq!(pixels[73 * 700 + 243], [255; 4]);
    assert_ne!(pixels[73 * 700 + 336], [255; 4]);
  }

  /// The screen of a death keeps the shape of its letters at each ratio of the view: on three
  /// views whose least stretch of the stage is the same, the ink of its texts fills the same
  /// columns about the middle of the view.
  #[test]
  fn the_screen_of_a_death_keeps_the_width_of_its_letters_at_each_ratio_of_the_view() {
    let gpu = Gpu::held();
    let font = SystemFont::find().expect("the system holds its fonts");
    let mut screen = Screen::new(gpu.painter_of(font));
    let shown = Shown { down: Some(Down { killer: Some("Wide".to_owned()) }), ..Shown::default() };
    let mut columns = |size: [u32; 2]| {
      let view = View::new(&EMPTY, size);
      let pixels = gpu.painted(size, |target| screen.draw(&view, &shown, target));
      let (width, left) = (size[0] as usize, 700 - size[0] as usize / 2);
      let inked = pixels.iter().enumerate().filter(|(_, pixel)| pixel[1] > 128);
      inked.map(|(at, _)| at % width + left).collect::<BTreeSet<usize>>()
    };
    let narrow = columns([1120, 800]);
    assert!(narrow.len() > 100);
    assert_eq!(columns([1400, 800]), narrow);
    assert_eq!(columns([1120, 1200]), narrow);
  }

  /// The log of a kill by the player, `Me killed Him`, after `steps` steps.
  fn killed(steps: u32) -> Feed {
    let names = BTreeMap::from([(Id(1), "Me".to_owned()), (Id(2), "Him".to_owned())]);
    let mut feed = Feed::default();
    feed.add(Line::Killed { by: Id(1), of: Id(2) }, Id(1), None, &names);
    for _ in 0..steps {
      feed.step();
    }
    feed
  }

  /// A view of 700 by 500 with the log of a kill by the player, whose texts each show one pixel at
  /// their left edge on their baseline: the line, right aligned at x 694.95 on the baseline 59.9,
  /// over its black shadow 1 pixel down and right, and the message of the kill, centred at x
  /// 350.975 on the baseline 83.945, in white and then in the colour of the kill, at its opacity.
  #[test]
  fn the_log_and_the_message_of_a_kill_show_their_texts_at_their_places_in_their_colours() {
    const BACK: [u8; 4] = [43, 47, 58, 255];
    const MINE: [u8; 4] = [251, 240, 157, 255];
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let view = View::new(&EMPTY, [700, 500]);
    let shown = Shown { feed: killed(0), ..Shown::default() };
    let pixels = gpu.painted([700, 500], |target| screen.draw(&view, &shown, target));
    let at = |pixels: &[[u8; 4]], x: usize, y: usize| pixels[y * 700 + x];
    let line =
      [at(&pixels, 630, 60), at(&pixels, 631, 61), at(&pixels, 640, 60), at(&pixels, 681, 61)];
    assert_eq!(line, [MINE, [0, 0, 0, 255], MINE, [0, 0, 0, 255]]);
    assert_eq!(
      (at(&pixels, 284, 84), at(&pixels, 389, 84), at(&pixels, 285, 85)),
      ([255; 4], MINE, BACK)
    );
    let shown = Shown { feed: killed(200), ..Shown::default() };
    let pixels = gpu.painted([700, 500], |target| screen.draw(&view, &shown, target));
    let quarter = at(&pixels, 284, 84);
    assert!((95..=97).contains(&quarter[0]) && (98..=100).contains(&quarter[1]), "{quarter:?}");
    assert_eq!(at(&pixels, 630, 60), MINE);
    let shown = Shown { feed: killed(280), ..Shown::default() };
    let pixels = gpu.painted([700, 500], |target| screen.draw(&view, &shown, target));
    assert_eq!((at(&pixels, 284, 84), at(&pixels, 630, 60)), (BACK, MINE));
  }

  /// A view of 700 by 500 with the image of the first level at the tenth frame of its clip and the
  /// message of a kill: the image shows its characters about the place of its clip, and the
  /// message shows over it in its colours.
  #[test]
  fn the_image_of_a_level_shows_its_characters_under_the_message_of_a_kill() {
    const BACK: [u8; 4] = [43, 47, 58, 255];
    const MINE: [u8; 4] = [251, 240, 157, 255];
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let view = View::new(&EMPTY, [700, 500]);
    let mut image = Image::default();
    image.play(Level::First);
    (1..10).for_each(|_| image.step());
    let frame = Frame { screen: [700.0, 500.0], time: 0.0, quality: Quality::High };
    let clip = image.shown().expect("the image shows");
    let streak = streak::characters(clip, streak::stage([700, 500]), frame);
    let mut inked = |shown: &Shown| {
      let pixels = gpu.painted([700, 500], |target| screen.draw(&view, shown, target));
      let ink = (100..240).flat_map(|y| (170..576).map(move |x| (x, y)));
      let count = ink.filter(|&(x, y)| pixels[y * 700 + x] != BACK).count();
      (count, pixels[84 * 700 + 284], pixels[84 * 700 + 389])
    };
    let (plain, white, mine) = inked(&Shown { feed: killed(0), ..Shown::default() });
    let (drawn, over, still) = inked(&Shown { streak, feed: killed(0), ..Shown::default() });
    assert_eq!((plain, white, mine), (0, [255; 4], MINE));
    assert!(drawn > 1000, "{drawn}");
    assert_eq!((over, still), (white, mine));
  }

  /// A view of 80 by 50 with the veil, a name under it near its bottom edge and the log over it
  /// near its top right corner, where the veil is near opaque: the veil covers the name and the
  /// back at its opacity, and the log shows over it.
  #[test]
  fn the_veil_covers_the_names_at_its_opacity_and_the_log_shows_over_it() {
    const BACK: [u8; 4] = [43, 47, 58, 255];
    const SAID: [u8; 4] = [251, 240, 157, 255];
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let view = View::new(&EMPTY, [80, 50]);
    let named = Named { name: "A".to_owned(), at: [8.0, 45.0], size: 12.0, opacity: 1.0 };
    let shown =
      |veil| Shown { names: vec![named.clone()], veil, feed: killed(0), ..Shown::default() };
    let at = |pixels: &[[u8; 4]], x: usize, y: usize| pixels[y * 80 + x];
    let mut seen = Vec::new();
    for veil in [1.0, 0.5] {
      let pixels = gpu.painted([80, 50], |target| screen.draw(&view, &shown(veil), target));
      seen.push((at(&pixels, 5, 45), at(&pixels, 20, 45), at(&pixels, 73, 6), at(&pixels, 40, 25)));
    }
    let wanted = [
      ([152, 21, 21, 255], [103, 20, 24, 255], SAID, BACK),
      ([203, 138, 138, 255], [73, 33, 41, 255], SAID, BACK),
    ];
    let near = |got: [u8; 4], want: [u8; 4]| got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 1);
    for (got, want) in seen.iter().zip(wanted) {
      let same = near(got.0, want.0) && near(got.1, want.1) && near(got.2, want.2);
      assert!(same && near(got.3, want.3), "{got:?} is not {want:?}");
    }
    let wide = View::new(&EMPTY, [160, 100]);
    let pixels = gpu.painted([160, 100], |target| screen.draw(&wide, &shown(1.0), target));
    assert_eq!((pixels[95 * 160 + 150], pixels[50 * 160 + 80]), ([143, 1, 1, 255], BACK));
  }

  /// The counter of the hits at its second frame, on a stage at the corner of the view: the middle
  /// of its streak shows white at its opacity over the screen of a death.
  #[test]
  fn the_counter_of_the_hits_shows_over_the_screen_of_a_death() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let view = View::new(&EMPTY, [700, 500]);
    let mut counter = Counter::default();
    counter.play();
    counter.step();
    let clip = counter.shown().expect("the counter shows").clone();
    let hit = Some(Hit { clip, matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0] });
    let down = Shown { down: Some(Down { killer: None }), ..Shown::default() };
    let shown = Shown { hit, ..down.clone() };
    let at = |pixels: Vec<[u8; 4]>| pixels[106 * 700 + 359];
    let under = at(gpu.painted([700, 500], |target| screen.draw(&view, &down, target)));
    let streak = at(gpu.painted([700, 500], |target| screen.draw(&view, &shown, target)));
    let over = under.map(|channel| 229.0 + f64::from(channel) * (1.0 - 0.8984));
    let near = streak.iter().zip(over).all(|(&got, want)| (f64::from(got) - want).abs() <= 1.0);
    assert!(near && under[0] < 200, "{streak:?} over {under:?}");
  }

  #[test]
  fn the_screen_shows_the_bottom_left_corner_of_the_world_over_the_back() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let mut view = View::new(&FIRST, [320, 200]);
    view.follow([0.0, 1000.0]);
    let pixels = gpu.painted([320, 200], |target| screen.draw(&view, &Shown::default(), target));
    let at = |x: usize, y: usize| pixels[y * 320 + x];
    assert_eq!(at(1, 195), [126, 138, 167, 255]);
    assert_eq!(at(2, 195), [75, 83, 100, 255]);
    assert_eq!(at(200, 50), [43, 47, 58, 255]);
  }

  #[test]
  fn a_tile_is_measured_once_for_each_map_and_scale_and_not_again_when_it_comes_back_into_view() {
    const BACK: [u8; 4] = [43, 47, 58, 255];
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let mut view = View::new(&FIRST, [320, 200]);
    let pan = |view: &mut View, step: u32| view.follow([f64::from(step * 100).min(3200.0), 1000.0]);
    pan(&mut view, 0);
    let grid = super::Grid::new(view.scale());
    let tiles = view.tiles(&grid);
    let first = (tiles[0].column, tiles[0].row);
    let side = i64::from(u32::from(super::TILE) * grid.cell());
    let [left, top] = tiles[0].origin.map(i64::from);
    let in_first = |at: usize| {
      let [x, y] = [at % 320, at / 320].map(|value| i64::try_from(value).expect("a pixel"));
      (left..left + side).contains(&x) && (top..top + side).contains(&y)
    };
    let shows_first = |pixels: &[[u8; 4]]| {
      (pixels.iter().enumerate()).any(|(at, pixel)| in_first(at) && *pixel != BACK)
    };
    let before = gpu.painted([320, 200], |target| screen.draw(&view, &Shown::default(), target));
    assert!(before.contains(&[126, 138, 167, 255]) && shows_first(&before));
    for step in 1..=40 {
      pan(&mut view, step);
      gpu.painted([320, 200], |target| screen.draw(&view, &Shown::default(), target));
    }
    assert!(!screen.kept.contains_key(&first));
    // A tile that is measured again would show its characters again, and one that is not shows
    // the glyphs that the screen keeps for it, here none.
    screen.glyphs.insert(first, Vec::new());
    let mut after = Vec::new();
    for step in (0..40).rev() {
      pan(&mut view, step);
      after = gpu.painted([320, 200], |target| screen.draw(&view, &Shown::default(), target));
    }
    assert!(!shows_first(&after));
    screen.glyphs.values_mut().for_each(Vec::clear);
    screen.kept.clear();
    view.key(&Key::Character("+".into()));
    let zoomed = gpu.painted([320, 200], |target| screen.draw(&view, &Shown::default(), target));
    assert!(zoomed.iter().any(|pixel| *pixel != BACK));
    view.show(DUSK);
    let earth = gpu.painted([320, 200], |target| screen.draw(&view, &Shown::default(), target));
    assert!(earth.contains(&[182, 126, 82, 255]) && !earth.contains(&[126, 138, 167, 255]));
    view.show(EMPTY);
    let emptied = gpu.painted([320, 200], |target| screen.draw(&view, &Shown::default(), target));
    assert!(emptied.iter().all(|pixel| *pixel == BACK));
  }

  /// Dusk Valley draws its sky behind the map, so no cell over the solid parts shows the back,
  /// while the grey map shows its plain back there.
  #[test]
  fn dusk_valley_draws_its_layers_behind_the_map_and_the_grey_map_draws_none() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let shown = Shown { time: 1.0, ..Shown::default() };
    let open = |pixels: &[[u8; 4]]| -> Vec<[u8; 4]> {
      (pixels.iter().enumerate())
        .filter(|&(at, _)| at % 320 >= 16 && at / 320 < 180)
        .map(|(_, pixel)| *pixel)
        .collect()
    };
    let grey = View::new(&FIRST, [320, 200]);
    let plain = gpu.painted([320, 200], |target| screen.draw(&grey, &shown, target));
    assert!(open(&plain).iter().all(|pixel| *pixel == [43, 47, 58, 255]));
    let dusk = View::new(&DUSK, [320, 200]);
    let sky = gpu.painted([320, 200], |target| screen.draw(&dusk, &shown, target));
    assert!(open(&sky).iter().all(|pixel| *pixel != [43, 47, 58, 255]));
  }

  #[test]
  fn the_screen_keeps_at_most_twice_the_tiles_that_it_shows_and_forgets_them_at_a_new_scale() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let mut view = View::new(&FIRST, [320, 200]);
    let shown = |view: &View| view.tiles(&super::Grid::new(view.scale())).len();
    for step in 0..40 {
      view.follow([f64::from(step * 100).min(3200.0), 1000.0]);
      gpu.painted([320, 200], |target| screen.draw(&view, &Shown::default(), target));
      assert!(screen.kept.len() <= 2 * shown(&view));
    }
    assert_eq!(screen.kept.len(), 2 * shown(&view));
    view.key(&Key::Character("+".into()));
    gpu.painted([320, 200], |target| screen.draw(&view, &Shown::default(), target));
    assert_eq!(screen.kept.len(), shown(&view));
  }
  #[test]
  fn a_sprite_shows_its_characters_at_its_patch_and_a_shining_look_its_glow_about_them() {
    const BACK: [u8; 4] = [43, 47, 58, 255];
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let view = View::new(&EMPTY, [80, 50]);
    let glyph = Glyph {
      column: 1,
      row: 0,
      level: 9,
      ink: [255, 0, 0],
      fill: [0; 3],
      opacity: 1.0,
      fill_opacity: 0.0,
    };
    let patch = Patch { x0: 16.0, y0: 8.0, columns: 2, rows: 1, width: 8, height: 8, points: 4 };
    let plain = Drawn { patch, glyphs: vec![glyph], look: Look::PLAIN };
    let shown = Shown { sprites: vec![Sprite::Cells(plain.clone())], ..Shown::default() };
    let pixels = gpu.painted([80, 50], |target| screen.draw(&view, &shown, target));
    let at = |pixels: &[[u8; 4]], x: usize, y: usize| pixels[y * 80 + x];
    assert_eq!(
      (at(&pixels, 25, 12), at(&pixels, 29, 12), at(&pixels, 20, 12)),
      ([255, 0, 0, 255], BACK, BACK)
    );
    let shine = Look { shine: Some([168.0, 85.0, 247.0, 0.75]), ..Look::PLAIN };
    let glowing = Drawn { look: shine, ..plain };
    let shown = Shown { sprites: vec![Sprite::Cells(glowing)], ..Shown::default() };
    let pixels = gpu.painted([80, 50], |target| screen.draw(&view, &shown, target));
    let near = at(&pixels, 22, 12);
    assert_eq!(at(&pixels, 25, 12), [255, 0, 0, 255]);
    assert!(near != BACK && near[2] > BACK[2] && near[0] > BACK[0], "{near:?}");
    assert_eq!(at(&pixels, 79, 49), BACK);
  }

  /// A figure on a small view, and the counter of the hits at its fourth frame over a larger one,
  /// at each quality: Medium and Low draw the figure with coarser cells and with no shadow under
  /// its feet, and Low draws the word of the counter with no glow.
  #[test]
  fn medium_and_low_draw_the_figure_with_no_shadow_and_low_the_word_of_the_counter_with_no_glow() {
    const QUALITIES: [Quality; 3] = [Quality::High, Quality::Medium, Quality::Low];
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let mut view = View::new(&EMPTY, [320, 200]);
    let [width, height] = view.shown();
    view.follow([-width / 2.0, -height / 2.0]);
    let figures = QUALITIES.map(|quality| {
      let frame = Frame { screen: [320.0, 200.0], time: 0.0, quality };
      let drawn = sprites::figure(&Clip::figure(), view.matrix(), frame);
      let sprites = drawn.into_iter().map(Sprite::Cells).collect();
      let shown = Shown { sprites, quality, ..Shown::default() };
      let pixels = gpu.painted([320, 200], |target| screen.draw(&view, &shown, target));
      [(159, 100), (156, 87), (150, 90)].map(|(x, y)| pixels[y * 320 + x])
    });
    assert_eq!(
      figures,
      [
        [[106, 108, 113, 255], [136, 59, 51, 255], [178, 199, 200, 255]],
        [[43, 47, 58, 255], [162, 85, 80, 255], [172, 191, 192, 255]],
        [[43, 47, 58, 255], [148, 63, 56, 255], [111, 130, 133, 255]],
      ]
    );
    let view = View::new(&EMPTY, [700, 500]);
    let mut counter = Counter::default();
    counter.play();
    for _ in 0..4 {
      counter.step();
    }
    let clip = counter.shown().expect("the counter shows").clone();
    let words = QUALITIES.map(|quality| {
      let hit = Some(Hit { clip: clip.clone(), matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0] });
      let shown = Shown { hit, quality, ..Shown::default() };
      gpu.painted([700, 500], |target| screen.draw(&view, &shown, target))[114 * 700 + 332]
    });
    assert_eq!(words, [[69, 75, 60, 255], [69, 75, 60, 255], [56, 61, 54, 255]]);
  }

  /// The halos that `draw` draws again on `screen`, each with the pixels of its texture, which the
  /// graphics adapter fills with the gradient of the halo: the processor draws none of them.
  fn halos_drawn(
    screen: &mut Screen<Halves>,
    draw: impl FnOnce(&mut Screen<Halves>),
  ) -> (usize, u32) {
    let size = |halo: &Halo| (halo.team, halo.rect[2], halo.rect[3], halo.radius);
    let before: Vec<_> = screen.halos.iter().map(|(halo, _)| size(halo)).collect();
    draw(screen);
    let again = screen.halos.iter().filter(|(halo, _)| !before.contains(&size(halo)));
    let pixels: Vec<u32> = again.map(|(_, tile)| tile.pixels()).collect();
    (pixels.len(), pixels.iter().sum())
  }

  /// The halo of the blue team, and of the red team, in a square of 136.5 pixels at (10, 10) on a
  /// view of 160 by 160 pixels, standing and down: the graphics adapter fills the square with the
  /// gradient of its team, from its colour at 35 percent in its middle to clear at its radius, at
  /// the opacity of its fighter, over the map, which shows clear past the radius. A halo at half
  /// opacity shows within 1 of its values, since each graphics adapter rounds the half of a channel
  /// in its own way.
  #[test]
  fn a_halo_shows_the_gradient_of_its_team_over_the_map_at_the_opacity_of_its_fighter() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let view = View::new(&EMPTY, [160, 160]);
    let mut drawn = |team, opacity| {
      let rect = [10.0, 10.0, 136.5, 136.5];
      let halo = Halo { team, rect, radius: 67.747_84, opacity };
      let shown = Shown { sprites: vec![Sprite::Halo(halo)], ..Shown::default() };
      let pixels = gpu.painted([160, 160], |target| screen.draw(&view, &shown, target));
      [(78, 78), (112, 78), (78, 140), (14, 14)].map(|(x, y)| pixels[y * 160 + x])
    };
    let back = [43, 47, 58, 255];
    let [blue, blue_down, red, red_down] =
      [(Team::Blue, 1.0), (Team::Blue, 0.5), (Team::Red, 1.0), (Team::Red, 0.5)]
        .map(|(team, opacity)| drawn(team, opacity));
    assert_eq!(
      [blue, red],
      [
        [[31, 33, 128, 255], [37, 42, 92, 255], [42, 47, 63, 255], back],
        [[118, 33, 41, 255], [80, 40, 49, 255], [49, 46, 56, 255], back],
      ]
    );
    let near = |got: [[u8; 4]; 4], want: [[u8; 4]; 4]| {
      got.iter().flatten().zip(want.iter().flatten()).all(|(got, want)| got.abs_diff(*want) <= 1)
    };
    let halves = [
      [[37, 40, 93, 255], [40, 44, 75, 255], [42, 47, 61, 255], back],
      [[80, 40, 49, 255], [61, 43, 53, 255], [46, 46, 57, 255], back],
    ];
    assert!(near(blue_down, halves[0]) && near(red_down, halves[1]), "{blue_down:?} {red_down:?}");
  }

  /// Each event of the halos, at the scale of the world on a window of 1440 by 900 points at a
  /// density of 2, draws on the processor no pixel: the graphics adapter draws the halo of a team
  /// once for the size of the halos, and each frame places it again. The first halo of the blue
  /// team draws its texture; its fighter that moves, that falls down, and a frame with no change
  /// draw none; the first halo of the red team draws its own; a zoom draws the halo of each team
  /// again at its new size; and a frame with no fighter of a team draws none.
  #[test]
  #[expect(clippy::float_cmp, reason = "the view shows 1600 units on 2880 pixels, 1.8 exactly")]
  fn each_event_of_the_halos_draws_on_the_processor_no_pixel() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let mut view = View::new(&EMPTY, [2880, 1800]);
    view.follow([800.0, 1300.0]);
    assert_eq!(view.scale(), 1.8);
    let mut event = |view: &View, fighters: &[(Team, [f64; 2], f64)]| {
      let halos = fighters.iter().filter_map(|&(team, feet, opacity)| {
        Halo::of(Some(team), feet, opacity, view.matrix()).map(Sprite::Halo)
      });
      let shown = Shown { sprites: halos.collect(), ..Shown::default() };
      let size = view.size();
      halos_drawn(&mut screen, |screen| {
        gpu.painted(size, |target| screen.draw(view, &shown, target));
      })
    };
    let blue = (Team::Blue, [1200.0, 1800.0], 1.0);
    let moved = (Team::Blue, [1210.0, 1795.0], 1.0);
    let down = (Team::Blue, [1210.0, 1795.0], 0.5);
    let red = (Team::Red, [1400.0, 1800.0], 1.0);
    let mut counts = vec![
      event(&view, &[blue]),
      event(&view, &[moved]),
      event(&view, &[down]),
      event(&view, &[down, red]),
      event(&view, &[down, red]),
    ];
    view.key(&Key::Character("+".into()));
    counts.push(event(&view, &[down, red]));
    counts.push(event(&view, &[]));
    let zoomed = (2, 2 * 292 * 292);
    let wanted = [(1, 246 * 246), (0, 0), (0, 0), (1, 246 * 246), (0, 0), zoomed, (0, 0)];
    assert_eq!(counts, wanted);
  }

  /// The board of a room of two players at `step`, where the player holds `kills`.
  fn two(step: u64, kills: u32) -> Board {
    let row = |me: bool, name: &str, kills: u32| Row {
      me,
      dead: false,
      name: name.to_owned(),
      role: 1,
      kills,
      deaths: 0,
      score: 0,
      team: None,
      flag: None,
    };
    let mut rows = vec![row(false, "Other", 1), row(true, "Player", kills)];
    rows.sort_by_key(|row| std::cmp::Reverse(row.kills));
    let (heading, room) = ("DeathMatch \u{b7} Grey map".to_owned(), "Quiet Harbor".to_owned());
    let (mode, points) = (Mode::DeathMatch, TeamPoints::default());
    Board { heading, room, step, mode, points, pause: 0, rows }
  }

  /// The board of a room of [`Mode::CaptureTheFlag`] at the step 280, where the player of the blue
  /// team holds `kills` and his team `captures` points, against a player of the red team, with
  /// `pause` seconds left of the pause at the end of a round.
  fn duel(kills: u32, captures: u32, pause: u32) -> Board {
    let row = |me: bool, name: &str, kills: u32, team: Team| Row {
      me,
      dead: false,
      name: name.to_owned(),
      role: 1,
      kills,
      deaths: 0,
      score: 0,
      team: Some(team),
      flag: None,
    };
    let rows = vec![row(true, "Player", kills, Team::Blue), row(false, "Other", 0, Team::Red)];
    let heading = "Capture The Flag \u{b7} Grey map".to_owned();
    let (mode, points) = (Mode::CaptureTheFlag, TeamPoints { blue: captures, red: 0 });
    Board { heading, room: "Quiet Harbor".to_owned(), step: 280, mode, points, pause, rows }
  }

  /// Each event of the board of a mode of teams, on a window of 1440 by 900 points at a density of
  /// 2, where the board stands at the scale 3.24, draws again only the parts that it changes, as
  /// the parts and the texts alone that the screen keeps count them, each with the pixels of its
  /// textures, which the slices of the veil, of the back of the board and of the backs and the
  /// edges of the rows keep small: the whole board with its two columns when it opens; nothing for
  /// a frame with no change; the kills of the player for his kill; the points of his team for a
  /// capture; the title, the words of the pause and its seconds when the round ends; the seconds
  /// alone for a new second of the pause; the texts that the next round changes again when it
  /// starts; and the line of the score and the back of the button when the board shuts.
  #[test]
  fn each_event_of_the_teams_and_of_the_pause_draws_again_only_the_parts_that_it_changes() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let size = [2880, 1800];
    let view = View::new(&FIRST, size);
    let points = TeamPoints { blue: 1, red: 0 };
    let tally = Tally { mode: Mode::CaptureTheFlag, limits: TWENTY, points, alive: 2 };
    let events = [
      Scores::Open(duel(0, 0, 0)),
      Scores::Open(duel(0, 0, 0)),
      Scores::Open(duel(1, 0, 0)),
      Scores::Open(duel(1, 1, 0)),
      Scores::Open(duel(1, 1, 20)),
      Scores::Open(duel(1, 1, 19)),
      Scores::Open(duel(1, 1, 0)),
      Scores::Shut(tally),
    ];
    let mut counts = Vec::new();
    for scores in events {
      let shown = Shown { scores: Some(scores), ..Shown::default() };
      counts.push(redrawn(&mut screen, |screen| {
        gpu.painted(size, |target| screen.draw(&view, &shown, target));
      }));
    }
    let (parts, pixels): (Vec<usize>, Vec<u32>) = counts.into_iter().unzip();
    assert_eq!(parts, [27, 0, 1, 1, 3, 1, 3, 5]);
    assert_eq!(pixels, [7_800, 0, 81, 81, 243, 81, 243, 1_590]);
  }

  /// A note of a win of the player at full opacity and the line of a room of
  /// [`Mode::TeamDeathMatch`] on a view of 2880 by 1800 pixels: the glyphs of the note show in its
  /// colour at the middle of the view, the points of the blue team show in its colour at the top of
  /// the view, and the quality of the graphics changes no pixel of them. At the first step of a
  /// note, its opacity is 0, and the view shows none of it.
  #[test]
  fn a_note_and_the_line_of_the_score_show_in_their_colours_whatever_the_quality() {
    const COLOUR: [u8; 4] = [0xff, 0xd2, 0x7a, 255];
    const BLUE: [u8; 4] = [0x55, 0x88, 0xff, 255];
    let gpu = Gpu::held();
    let font = SystemFont::find().expect("the system holds its fonts");
    let mut screen = Screen::new(gpu.painter_of(font));
    let size = [2880, 1800];
    let view = View::new(&EMPTY, size);
    let points = TeamPoints { blue: 10, red: 0 };
    let tally = Tally { mode: Mode::TeamDeathMatch, limits: TWENTY, points, alive: 2 };
    let shown = |steps: u32, quality| {
      let mut notes = Notes::default();
      notes.line(Line::Won(Id(1)), (Id(1), false), &BTreeMap::new());
      (0..steps).for_each(|_| notes.step());
      Shown { scores: Some(Scores::Shut(tally)), notes, quality, ..Shown::default() }
    };
    let mut painted = |shown: &Shown| gpu.painted(size, |target| screen.draw(&view, shown, target));
    let (high, low) = (painted(&shown(40, Quality::High)), painted(&shown(40, Quality::Low)));
    let first = painted(&shown(0, Quality::High));
    let count = |pixels: &[[u8; 4]], rows: std::ops::Range<usize>, colour: [u8; 4]| {
      pixels[rows.start * 2880..rows.end * 2880].iter().filter(|&&pixel| pixel == colour).count()
    };
    assert!(high == low, "the quality changes no pixel of the note and of the line");
    assert!(count(&high, 850..950, COLOUR) > 1000, "the glyphs of the note");
    assert!(count(&high, 10..60, BLUE) > 50, "the points of the blue team");
    assert_eq!((count(&first, 850..950, COLOUR), count(&first, 10..60, BLUE) > 50), (0, true));
  }

  /// Each event of the line of the score and of the notes on a window of 1440 by 900 points at a
  /// density of 2, where they stand at the scale 2.16 of the interface, draws on the processor only
  /// what it changes, as the parts, the texts alone and the notes that the screen keeps count them,
  /// each with the pixels of its textures: the button, INFO and the line of a room of
  /// [`Mode::DeathMatch`] at first; nothing for a frame with no change; the four texts of the line
  /// of [`Mode::TeamDeathMatch`] at a change of the mode; the points of the blue team alone for its
  /// kill; the text and the three pieces of the bar of a note of a win, once; nothing while the
  /// note comes, holds and fades, since the graphics adapter moves, stretches and fades it; and the
  /// note of a flag alone when it comes beside the note of the win.
  #[test]
  fn each_event_of_the_line_of_the_score_and_of_the_notes_draws_only_what_it_changes() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let size = [2880, 1800];
    let view = View::new(&FIRST, size);
    let tally =
      |mode, blue| Tally { mode, limits: TWENTY, points: TeamPoints { blue, red: 0 }, alive: 2 };
    let names = BTreeMap::from([(Id(1), "Me".to_owned())]);
    let won = |steps: u32| {
      let mut notes = Notes::default();
      notes.line(Line::TeamWon(Team::Blue), (Id(1), false), &names);
      (0..steps).for_each(|_| notes.step());
      notes
    };
    let mut both = won(120);
    both.flag(arena_sim::moves::Flagged::Captured(Team::Red), Id(1), Some(Team::Blue));
    let events = [
      (tally(Mode::DeathMatch, 0), Notes::default()),
      (tally(Mode::DeathMatch, 0), Notes::default()),
      (tally(Mode::TeamDeathMatch, 0), Notes::default()),
      (tally(Mode::TeamDeathMatch, 10), Notes::default()),
      (tally(Mode::TeamDeathMatch, 10), won(1)),
      (tally(Mode::TeamDeathMatch, 10), won(2)),
      (tally(Mode::TeamDeathMatch, 10), won(120)),
      (tally(Mode::TeamDeathMatch, 10), both),
    ];
    let mut counts = Vec::new();
    for (tally, notes) in events {
      let shown = Shown { scores: Some(Scores::Shut(tally)), notes, ..Shown::default() };
      counts.push(redrawn(&mut screen, |screen| {
        gpu.painted(size, |target| screen.draw(&view, &shown, target));
      }));
    }
    let (parts, pixels): (Vec<usize>, Vec<u32>) = counts.into_iter().unzip();
    assert_eq!(parts, [3, 0, 4, 1, 1, 0, 0, 1]);
    assert_eq!(pixels, [1_164, 0, 676, 169, 14_281, 0, 0, 14_026]);
  }

  /// Each event of the chat of a room on a window of 1440 by 900 points at a density of 2 draws on
  /// the processor only what it changes, as the parts and the texts alone that the screen keeps
  /// count them, each with the pixels of its textures: the first line; nothing for a frame with no
  /// change; the new line alone, since the line before it keeps its texture where it moves; the two
  /// tabs, the field, the hint and the caret when the field opens, under which the lines move and
  /// keep their textures; nothing when the caret blinks off; the text and the caret, which shows
  /// again, for a key; and the two tabs and the field when a player of a team switches to the
  /// channel Team.
  #[test]
  fn each_event_of_the_chat_of_a_room_draws_only_what_it_changes() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let size = [2880, 1800];
    let view = View::new(&FIRST, size);
    let said = |line: &str| {
      let talk =
        arena_protocol::Talk { channel: arena_protocol::Channel::All, line: line.to_owned() };
      Talked::Heard(arena_protocol::Heard { name: "Name".to_owned(), team: None, talk })
    };
    let key = |chat: &mut Chat, key: Key| chat.key(&key, ModifiersState::empty());
    let mut chat = Chat::default();
    chat.hear([said("one")]);
    let mut events = vec![chat.clone(), chat.clone()];
    chat.hear([said("two")]);
    events.push(chat.clone());
    key(&mut chat, Key::Named(NamedKey::Enter));
    events.push(chat.clone());
    (0..21).for_each(|_| chat.step());
    events.push(chat.clone());
    key(&mut chat, Key::Character("a".into()));
    events.push(chat.clone());
    chat.hold(Some(Team::Blue));
    key(&mut chat, Key::Named(NamedKey::Tab));
    events.push(chat);
    let mut counts = Vec::new();
    for chat in events {
      let shown = Shown { chat, ..Shown::default() };
      counts.push(redrawn(&mut screen, |screen| {
        gpu.painted(size, |target| screen.draw(&view, &shown, target));
      }));
    }
    let (parts, pixels): (Vec<usize>, Vec<u32>) = counts.into_iter().unzip();
    assert_eq!(parts, [1, 0, 1, 5, 0, 2, 3]);
    assert_eq!(pixels, [289, 0, 289, 14_164, 0, 162, 14_002]);
  }

  /// Each event of the scores on a window of 1440 by 900 points at a density of 2, where the board
  /// stands at the scale 3.24 and the button at 2.16, draws again only the parts that it changes,
  /// as the parts and the texts alone that the screen keeps count them, each with the pixels of its
  /// textures, which the slices of the veil, of the back of the board and of the backs of the rows
  /// and of the button keep small: the button, INFO and the line of the score at first; nothing for
  /// a frame with no change; the veil, the back, the texts and the rows of the board and the lit
  /// back of the button when it opens; nothing for a frame with no change; the time alone for a new
  /// second; the rows that the kill of the player moves and the texts that change for the kill; the
  /// back of the button when the board shuts, since the line keeps its text; and the back of the
  /// button alone when the board opens again on the same values.
  #[test]
  fn each_event_of_the_scores_draws_again_only_the_parts_that_it_changes() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let size = [2880, 1800];
    let view = View::new(&FIRST, size);
    let shut = Scores::Shut(Tally {
      mode: Mode::DeathMatch,
      limits: TWENTY,
      points: TeamPoints::default(),
      alive: 2,
    });
    let events = [
      shut.clone(),
      shut.clone(),
      Scores::Open(two(280, 0)),
      Scores::Open(two(280, 0)),
      Scores::Open(two(320, 0)),
      Scores::Open(two(320, 2)),
      shut,
      Scores::Open(two(320, 2)),
    ];
    let mut counts = Vec::new();
    for scores in events {
      let shown = Shown { scores: Some(scores), ..Shown::default() };
      counts.push(redrawn(&mut screen, |screen| {
        gpu.painted(size, |target| screen.draw(&view, &shown, target));
      }));
    }
    let (parts, pixels): (Vec<usize>, Vec<u32>) = counts.into_iter().unzip();
    assert_eq!(parts, [3, 0, 23, 0, 1, 5, 1, 1]);
    assert_eq!(pixels, [1_164, 0, 6_515, 0, 81, 2_215, 914, 914]);
  }

  /// The scenery that lives on the map draws each plain rectangle stretched from one pixel of its
  /// colour at its opacity, and no rectangle that covers no pixel, and each character from a glyph
  /// that the screen writes once for each character, colour and size, centred on its x, with the
  /// middle or the bottom of its em box at its y.
  #[test]
  fn the_scenery_draws_its_fills_and_its_characters_from_the_glyphs_that_it_holds() {
    use crate::living::{Baseline, Fill, Letter, Piece};
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let (colour, green) = ([200, 100, 0], [0, 255, 0]);
    let fill = |rect, opacity| Piece::Fill(Fill { rect, colour, opacity });
    let letter = |at, baseline| {
      Piece::Letter(Letter { character: '~', at, colour: green, opacity: 1.0, baseline })
    };
    let pieces = vec![
      fill([10.0, 20.0, 30.6, 9.6], 0.5),
      fill([60.0, 20.0, 0.2, 5.0], 1.0),
      letter([100.0, 50.0], Baseline::Middle),
      letter([120.0, 50.0], Baseline::Bottom),
    ];
    let shown =
      Shown { sprites: vec![Sprite::Living { pieces, figures: vec![] }], ..Shown::default() };
    let view = View::new(&EMPTY, [1600, 1000]);
    let pixels = gpu.painted([1600, 1000], |target| screen.draw(&view, &shown, target));
    let at = |x: usize, y: usize| pixels[y * 1600 + x];
    let back = [43, 47, 58, 255];
    let half = at(10, 20);
    assert!((121..=122).contains(&half[0]) && (73..=74).contains(&half[1]), "{half:?}");
    assert_eq!((at(40, 29), at(41, 20), at(10, 30), at(60, 20)), (half, back, back, back));
    assert_eq!((at(99, 48), at(119, 46), at(98, 48)), ([0, 255, 0, 255], [0, 255, 0, 255], back));
    assert_eq!(
      screen.letters.keys().copied().collect::<Vec<_>>(),
      [('~', green, 4.0_f64.to_bits())]
    );
    let wide = View::new(&EMPTY, [3200, 2000]);
    gpu.painted([3200, 2000], |target| screen.draw(&wide, &shown, target));
    assert_eq!(
      screen.letters.keys().copied().collect::<Vec<_>>(),
      [('~', green, 4.0_f64.to_bits())]
    );
    assert_eq!(screen.fills.len(), 1);
  }

  /// The reflection of a figure in a pond turns it upside down about the floor, squashes it and
  /// cuts it to the water, and a reflection with no figure draws nothing.
  #[test]
  fn the_scenery_draws_the_reflection_of_a_figure_in_its_pond() {
    use crate::cells::{Glyph, Patch};
    use crate::living::{Piece, Reflection};
    use crate::sprites::{Drawn, FIGURE};
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let green = [0, 255, 0];
    let glyph = Glyph {
      column: 0,
      row: 0,
      level: 9,
      ink: green,
      fill: green,
      opacity: 1.0,
      fill_opacity: 1.0,
    };
    let patch = Patch { x0: 50.0, y0: 70.0, columns: 1, rows: 1, width: 8, height: 8, points: 4 };
    let figure = Drawn { patch, glyphs: vec![glyph], look: FIGURE };
    let edge = vec![[40.0, 100.0], [40.0, 100.0], [60.0, 130.0], [80.0, 100.0]];
    let one = Reflection { person: 0, opacity: 1.0, sway: 0.0, floor: 100.0, edge };
    let none = Reflection { person: 1, ..one.clone() };
    let flat = Reflection { edge: vec![[40.0, 100.0], [80.0, 100.0]], ..one };
    let pieces = vec![Piece::Reflection(one), Piece::Reflection(none), Piece::Reflection(flat)];
    let living = Sprite::Living { pieces, figures: vec![Some(figure), None] };
    let shown = Shown { sprites: vec![living], ..Shown::default() };
    let view = View::new(&EMPTY, [1600, 1000]);
    let pixels = gpu.painted([1600, 1000], |target| screen.draw(&view, &shown, target));
    let at = |x: usize, y: usize| pixels[y * 1600 + x];
    let back = [43, 47, 58, 255];
    assert_eq!((at(55, 120), at(57, 121)), ([0, 255, 0, 255], [0, 255, 0, 255]));
    assert_eq!((at(55, 124), at(55, 118), at(55, 74), at(70, 120)), (back, back, back, back));
  }

  /// A far view, at the scale 1, draws cells of 4 pixels, which hold 4 units, and a near view, at
  /// the scale 4, cells of 8 pixels, which hold 2 units: the count of the tiles and of the
  /// characters of the map that one frame shows is the work that the view costs.
  #[test]
  fn a_frame_of_a_far_and_a_near_view_shows_the_characters_of_its_tiles() {
    let gpu = Gpu::held();
    let mut screen = Screen::new(gpu.painter());
    let mut view = View::new(&FIRST, [1600, 1000]);
    view.follow([2560.0, 1000.0]);
    for (zoom, cell, tiles, characters) in [(0, 4, 54, 26_673), (8, 8, 20, 2820)] {
      while view.scale() < 2f64.powf(f64::from(zoom) / 4.0) - 1e-9 {
        view.key(&Key::Character("+".into()));
      }
      gpu.painted([1600, 1000], |target| screen.draw(&view, &Shown::default(), target));
      let spots = view.tiles(&super::Grid::new(view.scale()));
      let shown: usize = (spots.iter())
        .map(|spot| screen.glyphs.get(&(spot.column, spot.row)).map_or(0, Vec::len))
        .sum();
      let got = (super::Grid::new(view.scale()).cell(), spots.len(), shown);
      assert_eq!(got, (cell, tiles, characters), "the zoom {zoom}");
    }
  }
}

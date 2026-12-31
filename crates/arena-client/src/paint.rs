//! The drawing of the cells with wgpu.
//!
//! The glyphs of a patch of cells are drawn into a texture of their own: each tile of the map
//! once, and the figure and its effects at each frame. Each frame then places on the target the
//! textures that the view shows. The colours blend in sRGB as they are stored, with no conversion
//! to linear light.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use wgpu::util::{BufferInitDescriptor, DeviceExt};

use crate::cells::{Glyph, RAMP};
use crate::font::Glyphs;
use crate::picture::Picture;

/// The glyph of one cell, as the shader of the patches reads it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Mark {
  cell: [u16; 2],
  level: u32,
  ink: [u8; 4],
  fill: [u8; 4],
  opacity: f32,
  fill_opacity: f32,
}

/// The pipelines that draw the patches of cells and place them on a target, with the glyphs of
/// their cells.
pub struct Painter<G> {
  device: wgpu::Device,
  queue: wgpu::Queue,
  glyphs: G,
  bake: wgpu::RenderPipeline,
  blur: wgpu::RenderPipeline,
  radial: wgpu::RenderPipeline,
  mirror: wgpu::RenderPipeline,
  show: wgpu::RenderPipeline,
  atlases: HashMap<[u32; 2], wgpu::TextureView>,
  screen: wgpu::Buffer,
  screen_group: wgpu::BindGroup,
}

/// A patch of cells, drawn into a texture, with its colours premultiplied, and the opacity and the
/// size in pixels at which a paint places it.
#[derive(Clone)]
pub struct Tile {
  view: wgpu::TextureView,
  size: [u32; 2],
  group: wgpu::BindGroup,
  opacity: f32,
  shown: [u32; 2],
}

/// The place of a tile on a target, as the shader of the places reads it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Spot {
  origin: [i32; 2],
  opacity: f32,
  shown: [u32; 2],
}

/// A mirror on the floor, in pixels of the window: a figure turns upside down about the line of the
/// floor, keeps `squash` of its height, moves by `sway` to the right, and shows only between the
/// floor and the points of `edge`, from left to right.
#[derive(Clone, Debug, PartialEq)]
pub struct Mirror {
  /// The y of the floor.
  pub floor: f64,
  /// The part of its height that the figure keeps.
  pub squash: f64,
  /// The pixels that the figure moves to the right.
  pub sway: f64,
  /// The points of the edge under the floor, at most [`POINTS`], from left to right.
  pub edge: Vec<[f64; 2]>,
}

/// The most stops of a gradient that [`Painter::radial`] draws.
pub const STOPS: usize = 4;

/// The most points of the edge of a [`Mirror`].
pub const POINTS: usize = 128;

/// A patch of cells to draw: its cells in a row and its rows, the size of a cell in pixels, a
/// margin of pixels about the cells, and the pixels that its texture cuts off at each side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
  /// The cells in a row and the rows.
  pub cells: [u32; 2],
  /// The width and the height of a cell, in pixels.
  pub cell: [u32; 2],
  /// The pixels of the texture about the cells, on each side.
  pub margin: u32,
  /// The pixels that the texture cuts off at its left, top, right and bottom sides, with the
  /// parts of the cells there.
  pub trim: [u32; 4],
}

impl<G: Glyphs> Painter<G> {
  /// The painter of targets of `format`, which must not be an sRGB format, so that the colours
  /// blend as they are stored.
  pub fn new(
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    glyphs: G,
  ) -> Self {
    let blend = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
    let texture = wgpu::TextureFormat::Rgba8Unorm;
    let bake = pipeline(&device, include_str!("bake.wgsl"), texture, &[MARKS], blend);
    let blur = pipeline(&device, include_str!("blur.wgsl"), texture, &[], None);
    let radial = pipeline(&device, include_str!("radial.wgsl"), texture, &[], None);
    let mirror = pipeline(&device, include_str!("reflect.wgsl"), texture, &[], None);
    let show = pipeline(&device, include_str!("show.wgsl"), format, &[SPOTS], blend);
    let screen = device.create_buffer(&wgpu::BufferDescriptor {
      label: Some("screen"),
      size: 16,
      usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
      mapped_at_creation: false,
    });
    let screen_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: Some("screen"),
      layout: &show.get_bind_group_layout(0),
      entries: &[wgpu::BindGroupEntry { binding: 0, resource: screen.as_entire_binding() }],
    });
    let atlases = HashMap::new();
    Self { device, queue, glyphs, bake, blur, radial, mirror, show, atlases, screen, screen_group }
  }

  /// Draws the glyphs of a patch of `plan` into a texture.
  pub fn bake(&mut self, plan: Plan, glyphs: &[Glyph]) -> Tile {
    let size = [0, 1].map(|at| {
      plan.cells[at] * plan.cell[at] + 2 * plan.margin - plan.trim[at] - plan.trim[at + 2]
    });
    let atlas = self
      .atlases
      .entry(plan.cell)
      .or_insert_with(|| atlas(&self.device, &self.queue, &self.glyphs, plan.cell));
    let [left, top] = [0, 1].map(|at| float(plan.margin) - float(plan.trim[at]));
    let sizes = [plan.cell[0], plan.cell[1], size[0], size[1]].map(float);
    let sizes = [sizes[0], sizes[1], sizes[2], sizes[3], left, top, 0.0, 0.0];
    let sizes = self.device.create_buffer_init(&BufferInitDescriptor {
      label: Some("sizes"),
      contents: bytemuck::cast_slice(&sizes),
      usage: wgpu::BufferUsages::UNIFORM,
    });
    let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: Some("patch"),
      layout: &self.bake.get_bind_group_layout(0),
      entries: &[
        wgpu::BindGroupEntry { binding: 0, resource: sizes.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(atlas) },
      ],
    });
    let view = self.texture(size);
    let mut encoder =
      self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
      let attachments = cleared(&view, wgpu::Color::TRANSPARENT);
      let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &attachments,
        ..wgpu::RenderPassDescriptor::default()
      });
      if !glyphs.is_empty() {
        let marks: Vec<Mark> = glyphs.iter().map(Mark::of).collect();
        let marks = self.device.create_buffer_init(&BufferInitDescriptor {
          label: Some("marks"),
          contents: bytemuck::cast_slice(&marks),
          usage: wgpu::BufferUsages::VERTEX,
        });
        pass.set_pipeline(&self.bake);
        pass.set_bind_group(0, &group, &[]);
        pass.set_vertex_buffer(0, marks.slice(..));
        pass.draw(0..4, 0..u32::try_from(glyphs.len()).unwrap_or(u32::MAX));
      }
    }
    self.queue.submit([encoder.finish()]);
    self.tile(view, size)
  }

  /// The glow of `tile`: its cover, blurred by a Gaussian of `sigma` pixels, in `colour`, its red,
  /// green, blue and opacity from 0 to 1.
  pub fn glow(&self, tile: &Tile, sigma: f64, colour: [f64; 4]) -> Tile {
    let across = self.texture(tile.size);
    self.blurred(&tile.view, &across, [1.0, 0.0], sigma, [1.0; 4]);
    let glow = self.texture(tile.size);
    let [red, green, blue, opacity] = colour;
    let shade = [red * opacity, green * opacity, blue * opacity, opacity];
    self.blurred(&across, &glow, [0.0, 1.0], sigma, shade);
    self.tile(glow, tile.size)
  }

  /// A texture of `size` pixels filled with a radial gradient about the pixel `centre`. Each of
  /// `stops`, at most [`STOPS`] in the order of their places, holds its place, from 0 at the
  /// centre to 1 at `radius` pixels away, its colour and its opacity from 0 to 1. A pixel takes
  /// the colour of the first stop up to its place, of the last stop from its place, and a mix of
  /// the two stops about it between. The colours mix before their opacity multiplies them, as the
  /// gradient of a canvas mixes them.
  pub fn radial(
    &self,
    size: [u32; 2],
    centre: [f64; 2],
    radius: f64,
    stops: &[(f64, [u8; 3], f64)],
  ) -> Tile {
    let stops = &stops[..stops.len().min(STOPS)];
    let count = u32::try_from(stops.len()).unwrap_or(0);
    let head = [single(centre[0]), single(centre[1]), single(radius), float(count)];
    let mut places = [1.0; STOPS];
    let mut colours = [0.0; 4 * STOPS];
    for (at, &(place, [red, green, blue], opacity)) in stops.iter().enumerate() {
      places[at] = single(place);
      let channels = [red, green, blue].map(|value| f32::from(value) / 255.0);
      colours[4 * at..4 * at + 4].copy_from_slice(&[
        channels[0],
        channels[1],
        channels[2],
        single(opacity),
      ]);
    }
    let values: Vec<f32> = head.into_iter().chain(places).chain(colours).collect();
    let values = self.device.create_buffer_init(&BufferInitDescriptor {
      label: Some("radial"),
      contents: bytemuck::cast_slice(&values),
      usage: wgpu::BufferUsages::UNIFORM,
    });
    let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: Some("radial"),
      layout: &self.radial.get_bind_group_layout(0),
      entries: &[wgpu::BindGroupEntry { binding: 0, resource: values.as_entire_binding() }],
    });
    let view = self.texture(size);
    let mut encoder =
      self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
      let attachments = cleared(&view, wgpu::Color::TRANSPARENT);
      let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &attachments,
        ..wgpu::RenderPassDescriptor::default()
      });
      pass.set_pipeline(&self.radial);
      pass.set_bind_group(0, &group, &[]);
      pass.draw(0..4, 0..1);
    }
    self.queue.submit([encoder.finish()]);
    self.tile(view, size)
  }

  /// The texture of `source`, whose top left corner stands at the pixel `origin` of the window, in
  /// `mirror`, with the pixel of its top left corner, or none when the mirror covers no pixel. The
  /// graphics adapter turns, squashes and cuts the source.
  pub fn reflect(
    &self,
    source: &Tile,
    origin: [i32; 2],
    mirror: &Mirror,
  ) -> Option<(Tile, [i32; 2])> {
    let edge = &mirror.edge[..mirror.edge.len().min(POINTS)];
    let left = edge.iter().map(|point| point[0]).fold(f64::INFINITY, f64::min).floor();
    let right = edge.iter().map(|point| point[0]).fold(f64::NEG_INFINITY, f64::max).ceil();
    let top = mirror.floor.floor();
    let bottom = edge.iter().map(|point| point[1]).fold(mirror.floor, f64::max).ceil();
    let size = [right - left, bottom - top].map(side);
    if size.contains(&0) {
      return None;
    }
    let count = u32::try_from(edge.len()).unwrap_or(0);
    let head = [f64::from(origin[0]), f64::from(origin[1]), left, top];
    let line = [mirror.floor, mirror.squash, mirror.sway, f64::from(count)];
    let mut values: Vec<f32> = head.into_iter().chain(line).map(single).collect();
    values.extend(edge.iter().flatten().map(|&at| single(at)));
    values.resize(8 + 2 * POINTS, 0.0);
    let values = self.device.create_buffer_init(&BufferInitDescriptor {
      label: Some("mirror"),
      contents: bytemuck::cast_slice(&values),
      usage: wgpu::BufferUsages::UNIFORM,
    });
    let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: Some("mirror"),
      layout: &self.mirror.get_bind_group_layout(0),
      entries: &[
        wgpu::BindGroupEntry { binding: 0, resource: values.as_entire_binding() },
        wgpu::BindGroupEntry {
          binding: 1,
          resource: wgpu::BindingResource::TextureView(&source.view),
        },
      ],
    });
    let view = self.texture(size);
    let mut encoder =
      self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
      let attachments = cleared(&view, wgpu::Color::TRANSPARENT);
      let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &attachments,
        ..wgpu::RenderPassDescriptor::default()
      });
      pass.set_pipeline(&self.mirror);
      pass.set_bind_group(0, &group, &[]);
      pass.draw(0..4, 0..1);
    }
    self.queue.submit([encoder.finish()]);
    Some((self.tile(view, size), [corner(left), corner(top)]))
  }

  /// The texture of `picture`, whose colours are premultiplied, as the colours of a tile are.
  pub fn picture(&self, picture: &Picture) -> Tile {
    let size = picture.size();
    let bytes = picture.bytes();
    let texture = self.device.create_texture_with_data(
      &self.queue,
      &wgpu::TextureDescriptor {
        label: Some("picture"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
      },
      wgpu::util::TextureDataOrder::LayerMajor,
      bytes.as_flattened(),
    );
    self.tile(texture.create_view(&wgpu::TextureViewDescriptor::default()), size)
  }

  /// The glyphs and the fonts of the painter.
  pub fn font(&self) -> &G {
    &self.glyphs
  }

  /// Fills the target of `size` pixels with `back`, and places each tile at its opacity and its
  /// size with its top left corner at its origin, in pixels of the target.
  pub fn paint(
    &self,
    target: &wgpu::TextureView,
    size: [u32; 2],
    back: [u8; 3],
    tiles: &[(&Tile, [i32; 2])],
  ) {
    let screen = [float(size[0]), float(size[1]), 0.0, 0.0];
    self.queue.write_buffer(&self.screen, 0, bytemuck::cast_slice(&screen));
    let back = back.map(|channel| f64::from(channel) / 255.0);
    let back = wgpu::Color { r: back[0], g: back[1], b: back[2], a: 1.0 };
    let mut encoder =
      self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
      let attachments = cleared(target, back);
      let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &attachments,
        ..wgpu::RenderPassDescriptor::default()
      });
      if !tiles.is_empty() {
        let spots: Vec<Spot> = tiles
          .iter()
          .map(|&(tile, origin)| Spot { origin, opacity: tile.opacity, shown: tile.shown })
          .collect();
        let spots = self.device.create_buffer_init(&BufferInitDescriptor {
          label: Some("spots"),
          contents: bytemuck::cast_slice(&spots),
          usage: wgpu::BufferUsages::VERTEX,
        });
        pass.set_pipeline(&self.show);
        pass.set_bind_group(0, &self.screen_group, &[]);
        pass.set_vertex_buffer(0, spots.slice(..));
        for (&(tile, _), index) in tiles.iter().zip(0u32..) {
          pass.set_bind_group(1, &tile.group, &[]);
          pass.draw(0..4, index..index + 1);
        }
      }
    }
    self.queue.submit([encoder.finish()]);
  }

  fn texture(&self, size: [u32; 2]) -> wgpu::TextureView {
    let texture = self.device.create_texture(&wgpu::TextureDescriptor {
      label: Some("patch"),
      size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
      mip_level_count: 1,
      sample_count: 1,
      dimension: wgpu::TextureDimension::D2,
      format: wgpu::TextureFormat::Rgba8Unorm,
      usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
      view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
  }

  fn tile(&self, view: wgpu::TextureView, size: [u32; 2]) -> Tile {
    let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: Some("tile"),
      layout: &self.show.get_bind_group_layout(1),
      entries: &[wgpu::BindGroupEntry {
        binding: 0,
        resource: wgpu::BindingResource::TextureView(&view),
      }],
    });
    Tile { view, size, group, opacity: 1.0, shown: size }
  }

  /// Draws on `target` the cover of `source` blurred along `step` by a Gaussian of `sigma`
  /// pixels, in the premultiplied `colour`.
  fn blurred(
    &self,
    source: &wgpu::TextureView,
    target: &wgpu::TextureView,
    step: [f32; 2],
    sigma: f64,
    colour: [f64; 4],
  ) {
    let reach = (3.0 * sigma).ceil();
    let values = [step[0], step[1], single(sigma), single(reach)];
    let blur: Vec<f32> = values.into_iter().chain(colour.map(single)).collect();
    let blur = self.device.create_buffer_init(&BufferInitDescriptor {
      label: Some("blur"),
      contents: bytemuck::cast_slice(&blur),
      usage: wgpu::BufferUsages::UNIFORM,
    });
    let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: Some("blur"),
      layout: &self.blur.get_bind_group_layout(0),
      entries: &[
        wgpu::BindGroupEntry { binding: 0, resource: blur.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(source) },
      ],
    });
    let mut encoder =
      self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
      let attachments = cleared(target, wgpu::Color::TRANSPARENT);
      let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &attachments,
        ..wgpu::RenderPassDescriptor::default()
      });
      pass.set_pipeline(&self.blur);
      pass.set_bind_group(0, &group, &[]);
      pass.draw(0..4, 0..1);
    }
    self.queue.submit([encoder.finish()]);
  }
}

impl Tile {
  /// The same tile at the opacity `opacity`, from 0 to 1.
  #[must_use]
  pub fn faded(&self, opacity: f64) -> Self {
    Self { opacity: single(opacity), ..self.clone() }
  }

  /// The same tile shown on `size` pixels: each of its pixels stretches over its part of them, so a
  /// tile of one pixel fills them all with its colour.
  #[must_use]
  pub fn stretched(&self, size: [u32; 2]) -> Self {
    Self { shown: size, ..self.clone() }
  }
}

#[cfg(test)]
impl Tile {
  /// The pixels of its texture, which the processor or the graphics adapter drew.
  pub(crate) fn pixels(&self) -> u32 {
    self.size[0] * self.size[1]
  }
}

impl Mark {
  fn of(glyph: &Glyph) -> Self {
    let [r, g, b] = glyph.ink;
    let [fr, fg, fb] = glyph.fill;
    Self {
      cell: [glyph.column, glyph.row],
      level: u32::from(glyph.level),
      ink: [r, g, b, 255],
      fill: [fr, fg, fb, 255],
      opacity: single(glyph.opacity),
      fill_opacity: single(glyph.fill_opacity),
    }
  }
}

const MARKS: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
  array_stride: size_of::<Mark>() as u64,
  step_mode: wgpu::VertexStepMode::Instance,
  attributes: &wgpu::vertex_attr_array![
    0 => Uint16x2, 1 => Uint32, 2 => Unorm8x4, 3 => Unorm8x4, 4 => Float32, 5 => Float32
  ],
};

const SPOTS: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
  array_stride: size_of::<Spot>() as u64,
  step_mode: wgpu::VertexStepMode::Instance,
  attributes: &wgpu::vertex_attr_array![0 => Sint32x2, 1 => Float32, 2 => Uint32x2],
};

fn pipeline(
  device: &wgpu::Device,
  source: &str,
  format: wgpu::TextureFormat,
  buffers: &[wgpu::VertexBufferLayout<'_>],
  blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
  let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
    label: None,
    source: wgpu::ShaderSource::Wgsl(source.into()),
  });
  let buffers: Vec<_> = buffers.iter().cloned().map(Some).collect();
  device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
    label: None,
    layout: None,
    vertex: wgpu::VertexState {
      module: &module,
      entry_point: None,
      compilation_options: wgpu::PipelineCompilationOptions::default(),
      buffers: &buffers,
    },
    primitive: wgpu::PrimitiveState {
      topology: wgpu::PrimitiveTopology::TriangleStrip,
      ..wgpu::PrimitiveState::default()
    },
    depth_stencil: None,
    multisample: wgpu::MultisampleState::default(),
    fragment: Some(wgpu::FragmentState {
      module: &module,
      entry_point: None,
      compilation_options: wgpu::PipelineCompilationOptions::default(),
      targets: &[Some(wgpu::ColorTargetState {
        format,
        blend,
        write_mask: wgpu::ColorWrites::ALL,
      })],
    }),
    multiview_mask: None,
    cache: None,
  })
}

fn cleared(
  view: &wgpu::TextureView,
  clear: wgpu::Color,
) -> [Option<wgpu::RenderPassColorAttachment<'_>>; 1] {
  [Some(wgpu::RenderPassColorAttachment {
    view,
    depth_slice: None,
    resolve_target: None,
    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
  })]
}

/// The glyph of each character of the ramp side by side, each in one cell of `cell` pixels.
fn atlas(
  device: &wgpu::Device,
  queue: &wgpu::Queue,
  glyphs: &impl Glyphs,
  cell: [u32; 2],
) -> wgpu::TextureView {
  let [width, height] = cell.map(|side| side as usize);
  let slots = u32::from(u8::try_from(RAMP.len()).unwrap_or(u8::MAX));
  let masks: Vec<Vec<u8>> = RAMP.iter().map(|&character| glyphs.draw(character, cell)).collect();
  let mut bytes = Vec::with_capacity(masks.len() * width * height);
  for row in 0..height {
    for mask in &masks {
      bytes.extend_from_slice(&mask[row * width..(row + 1) * width]);
    }
  }
  let texture = device.create_texture_with_data(
    queue,
    &wgpu::TextureDescriptor {
      label: Some("atlas"),
      size: wgpu::Extent3d { width: slots * cell[0], height: cell[1], depth_or_array_layers: 1 },
      mip_level_count: 1,
      sample_count: 1,
      dimension: wgpu::TextureDimension::D2,
      format: wgpu::TextureFormat::R8Unorm,
      usage: wgpu::TextureUsages::TEXTURE_BINDING,
      view_formats: &[],
    },
    wgpu::util::TextureDataOrder::LayerMajor,
    &bytes,
  );
  texture.create_view(&wgpu::TextureViewDescriptor::default())
}

#[expect(clippy::cast_possible_truncation, reason = "the shaders read their numbers in f32")]
fn single(value: f64) -> f32 {
  value as f32
}

#[expect(
  clippy::cast_precision_loss,
  reason = "a size in pixels is far under 2^24, which an f32 holds whole"
)]
fn float(pixels: u32) -> f32 {
  pixels as f32
}

#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "a side of a mirror is a whole number of pixels from 0, far under 2^32"
)]
fn side(pixels: f64) -> u32 {
  pixels as u32
}

#[expect(
  clippy::cast_possible_truncation,
  reason = "a corner of a mirror is a whole pixel of a window, far under 2^31"
)]
fn corner(pixel: f64) -> i32 {
  pixel as i32
}

#[cfg(test)]
mod tests {
  use arena_sim::map::FIRST;

  use super::{Mirror, Plan};
  use crate::cells::Ground;
  use crate::cells::{BACK, Grid, TILE};
  use crate::gpu::Gpu;
  use crate::picture::Picture;

  fn tile(grid: Grid) -> Plan {
    Plan { cells: [u32::from(TILE); 2], cell: [grid.cell(); 2], margin: 0, trim: [0; 4] }
  }

  #[test]
  fn each_cell_shows_its_ink_over_its_fill_at_its_opacity_over_the_back() {
    let gpu = Gpu::held();
    let mut painter = gpu.painter();
    let grid = Grid::new(2.0);
    let tile = painter.bake(tile(grid), &grid.tile(&Ground::new(&FIRST), 43, 16));
    let pixels =
      gpu.painted([192, 192], |target| painter.paint(target, [192, 192], BACK, &[(&tile, [0, 0])]));
    let at = |x: u32, y: u32| pixels[(y * 192 + x) as usize];
    assert_eq!(at(35 * 4 + 1, 42 * 4 + 2), [126, 138, 167, 255]);
    assert_eq!(at(35 * 4 + 3, 42 * 4 + 2), [75, 83, 100, 255]);
    assert_eq!(at(80, 80), [43, 47, 58, 255]);
    assert_eq!(at(34 * 4 + 1, 42 * 4 + 2), [82, 89, 109, 255]);
    assert_eq!(at(34 * 4 + 3, 42 * 4 + 2), [55, 60, 74, 255]);
  }

  #[test]
  fn a_tile_stands_at_its_origin_on_the_target() {
    let gpu = Gpu::held();
    let mut painter = gpu.painter();
    let grid = Grid::new(1.0);
    let tile = painter.bake(tile(grid), &grid.tile(&Ground::new(&FIRST), 0, 2));
    let pixels =
      gpu.painted([64, 64], |target| painter.paint(target, [64, 64], BACK, &[(&tile, [-8, 16])]));
    let at = |x: u32, y: u32| pixels[(y * 64 + x) as usize];
    assert_eq!(at(1, 18), [126, 138, 167, 255]);
    assert_eq!(at(3, 18), [75, 83, 100, 255]);
    assert_eq!(at(1, 10), [43, 47, 58, 255]);
    assert_eq!(at(40, 18), [43, 47, 58, 255]);
  }

  #[test]
  fn a_picture_shows_its_premultiplied_pixels_over_the_back_that_the_paint_gives() {
    let gpu = Gpu::held();
    let painter = gpu.painter();
    let mut picture = Picture::new([2, 1], 1.0, [0.0, 0.0]);
    picture.fill([0.0, 0.0, 1.5, 1.0], [255, 255, 255]);
    let tile = painter.picture(&picture);
    let pixels =
      gpu.painted([3, 1], |target| painter.paint(target, [3, 1], [0, 0, 0], &[(&tile, [1, 0])]));
    assert_eq!(pixels, [[0, 0, 0, 255], [255, 255, 255, 255], [128, 128, 128, 255]]);
  }

  #[test]
  fn a_stretched_picture_shows_each_of_its_pixels_over_its_part_of_the_size() {
    let gpu = Gpu::held();
    let painter = gpu.painter();
    let mut picture = Picture::new([2, 1], 1.0, [0.0, 0.0]);
    picture.fill([0.0, 0.0, 1.0, 1.0], [255, 255, 255]);
    let tile = painter.picture(&picture).stretched([4, 2]);
    let pixels =
      gpu.painted([5, 2], |target| painter.paint(target, [5, 2], [0, 0, 0], &[(&tile, [1, 0])]));
    let (black, white) = ([0, 0, 0, 255], [255, 255, 255, 255]);
    assert_eq!(pixels, [[black, white, white, black, black]; 2].concat());
  }

  #[test]
  fn a_tile_with_no_glyph_and_a_view_with_no_tile_show_only_the_back() {
    let gpu = Gpu::held();
    let mut painter = gpu.painter();
    let grid = Grid::new(1.0);
    let glyphs = grid.tile(&Ground::new(&FIRST), 2, 0);
    assert_eq!(glyphs, []);
    let empty = painter.bake(tile(grid), &glyphs);
    let back = vec![[43, 47, 58, 255]; 16 * 16];
    assert_eq!(
      gpu.painted([16, 16], |target| painter.paint(target, [16, 16], BACK, &[(&empty, [0, 0])])),
      back
    );
    assert_eq!(gpu.painted([16, 16], |target| painter.paint(target, [16, 16], BACK, &[])), back);
  }

  /// A mirror turns its source upside down about the floor, squashes it, moves it by its sway, and
  /// shows it only between the floor and its edge, and a mirror with no depth covers no pixel.
  #[test]
  fn a_mirror_turns_squashes_and_cuts_its_source() {
    let gpu = Gpu::held();
    let painter = gpu.painter();
    let mut picture = Picture::new([4, 8], 1.0, [0.0, 0.0]);
    picture.fill([0.0, 0.0, 4.0, 4.0], [255, 0, 0]);
    picture.fill([0.0, 4.0, 4.0, 4.0], [0, 0, 255]);
    let source = painter.picture(&picture);
    let edge = vec![[2.0, 10.0], [2.0, 10.0], [6.0, 16.0], [10.0, 10.0]];
    let mirror = Mirror { floor: 10.0, squash: 0.5, sway: 1.0, edge };
    let (tile, corner) =
      painter.reflect(&source, [1, 2], &mirror).expect("the mirror covers pixels");
    assert_eq!(corner, [2, 10]);
    let pixels = gpu
      .painted([12, 20], |target| painter.paint(target, [12, 20], [0, 0, 0], &[(&tile, corner)]));
    let at = |x: usize, y: usize| pixels[y * 12 + x];
    let (blue, red, black) = ([0, 0, 255, 255], [255, 0, 0, 255], [0, 0, 0, 255]);
    assert_eq!((at(3, 10), at(4, 11), at(5, 12), at(5, 13)), (blue, blue, red, red));
    assert_eq!(
      (at(6, 14), at(1, 10), at(2, 16), at(9, 13), at(6, 9)),
      (black, black, black, black, black)
    );
    let flat = Mirror { edge: vec![[2.0, 10.0], [10.0, 10.0]], ..mirror };
    assert!(painter.reflect(&source, [1, 2], &flat).is_none());
  }
}

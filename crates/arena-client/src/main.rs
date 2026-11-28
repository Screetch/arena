//! The window of the client: it moves the events of the window to the play, draws each frame at
//! the time of the window, and says the state of the connection in its title.
//!
//! The client opens on its sign-in screen, connects once the player sends a name, and shows the
//! lobby of the server, from which the player enters a room or opens the screen that creates one.
//! On a system,
//! `arena-client [--server <url>] [--name <name>] [--frames <n>]` plays on the server at the URL,
//! by default `ws://127.0.0.1:7800`, signs in at once under the name when it is given and enters a
//! room at once, and ends after n frames played in a room, as the gate does under a virtual
//! display. In a browser, the window is a canvas that the page sizes, wgpu draws with WebGPU, else
//! with WebGL2, the client plays on the server that the page names, signs in at once under the
//! parameter `name` of the page when it is given and enters a room at once, and the text of the
//! page says the state of the connection. The pointer of the system shows over the sign-in screen,
//! the lobby and the screen that creates a room, as a text cursor over a field and a hand over a
//! button, a row or a list that opens.
//!
//! When the window loses the focus or stops to show, the play lets go each key and the button of
//! the player. A window that does not show draws no frame, so the client wakes each second to play
//! a frame that it does not draw: the play hears the server, and keeps only its last states.

use std::sync::Arc;
use std::time::Duration;

use arena_client::font;
use arena_client::lobby::Cursor;
use arena_client::online::Socket;
use arena_client::paint::Painter;
use arena_client::screen::Screen;
use arena_client::stage::{Showing, Stage};
use arena_sim::map::FIRST;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, Modifiers, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{
  ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy, OwnedDisplayHandle,
};
use winit::window::{CursorIcon, Window, WindowAttributes, WindowId};

/// The longest time between two frames of the play, while the window draws none.
const WAKE: Duration = Duration::from_secs(1);

#[cfg(not(target_arch = "wasm32"))]
type Font = font::SystemFont;
#[cfg(target_arch = "wasm32")]
type Font = font::CanvasFont;

/// The graphics of the window, or why they cannot draw.
type Opened = Result<Open, Error>;

#[derive(Debug, thiserror::Error)]
enum Error {
  #[cfg(not(target_arch = "wasm32"))]
  #[error("the client takes --server <url>, --name <name> and --frames <n>, each with its value")]
  Usage,
  #[cfg(not(target_arch = "wasm32"))]
  #[error("--frames takes a whole number of frames")]
  Frames(#[from] std::num::ParseIntError),
  #[cfg(not(target_arch = "wasm32"))]
  #[error("--server takes the URL of a WebSocket, as ws://127.0.0.1:{}", arena_protocol::PORT)]
  Server(#[from] tokio_tungstenite::tungstenite::Error),
  #[error(transparent)]
  Font(#[from] font::Error),
  #[error("the loop of the events of the window fails")]
  Events(#[from] winit::error::EventLoopError),
  #[error("the window cannot open")]
  Window(#[from] winit::error::OsError),
  #[error("the window gives no surface to draw on")]
  Surface(#[from] wgpu::CreateSurfaceError),
  #[error("no graphics adapter can draw on the window")]
  Adapter(#[from] wgpu::RequestAdapterError),
  #[error("the graphics adapter gives no device")]
  Device(#[from] wgpu::RequestDeviceError),
  #[error("the graphics adapter cannot draw on the surface of the window")]
  Format,
}

struct Client {
  /// The frames that the client plays on the server before it ends, when a number is given.
  frames: Option<u32>,
  /// The name under which the client signs in at once, when one is given.
  name: Option<String>,
  start: Option<(Font, Socket)>,
  open: Option<Open>,
  proxy: EventLoopProxy<Opened>,
  fault: Option<Error>,
}

struct Open {
  window: Arc<Window>,
  surface: wgpu::Surface<'static>,
  device: wgpu::Device,
  queue: wgpu::Queue,
  config: wgpu::SurfaceConfiguration,
  screen: Screen<Font>,
  stage: Stage<Socket>,
  /// Says whether the keys of the keyboard are held with no modifier.
  plain: bool,
  /// The pointer of the system that the window shows, which the pointer of the game replaces
  /// over the play.
  cursor: Option<Cursor>,
  title: String,
  clock: Clock,
  /// The time of the last frame of the play, in the seconds of the clock.
  played: f64,
}

/// The command line of the client of a system.
#[cfg(not(target_arch = "wasm32"))]
struct Arguments {
  server: String,
  name: Option<String>,
  frames: Option<u32>,
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Error> {
  let Arguments { server, name, frames } =
    arguments(&std::env::args().skip(1).collect::<Vec<_>>())?;
  let font = Font::find()?;
  let text = font.text(font::Family::Arial.into());
  eprintln!("arena draws its characters with the font {}, and its text with {text}", font.name());
  eprintln!("arena plays on the server at {server}");
  let events = EventLoop::with_user_event().build()?;
  let mut client = Client::new(&events, frames, name, font, Socket::new(&server));
  events.run_app(&mut client)?;
  client.fault.map_or(Ok(()), Err)
}

#[cfg(not(target_arch = "wasm32"))]
fn arguments(words: &[String]) -> Result<Arguments, Error> {
  use tokio_tungstenite::tungstenite::client::IntoClientRequest;
  let server = format!("ws://127.0.0.1:{}", arena_protocol::PORT);
  let mut arguments = Arguments { server, name: None, frames: None };
  let mut words = words.iter();
  while let Some(flag) = words.next() {
    let value = words.next().ok_or(Error::Usage)?;
    match flag.as_str() {
      "--frames" => arguments.frames = Some(value.parse()?),
      "--name" => arguments.name = Some(value.clone()),
      "--server" => {
        value.as_str().into_client_request()?;
        arguments.server.clone_from(value);
      }
      _ => return Err(Error::Usage),
    }
  }
  Ok(arguments)
}

#[cfg(target_arch = "wasm32")]
fn main() {
  use winit::platform::web::EventLoopExtWebSys;
  let started = Font::new().map_err(Error::from).and_then(|font| {
    let events = EventLoop::with_user_event().build()?;
    Ok((events, font))
  });
  match started {
    Ok((events, font)) => {
      let client = Client::new(&events, None, page_name(), font, Socket::page());
      events.spawn_app(client);
    }
    Err(fault) => report(&fault),
  }
}

/// The parameter `name` of the address of the page, as `?name=Hello`.
#[cfg(target_arch = "wasm32")]
fn page_name() -> Option<String> {
  let search = web_sys::window().and_then(|window| window.location().search().ok())?;
  web_sys::UrlSearchParams::new_with_str(&search).ok()?.get("name")
}

impl Client {
  fn new(
    events: &EventLoop<Opened>,
    frames: Option<u32>,
    name: Option<String>,
    font: Font,
    link: Socket,
  ) -> Self {
    let (start, proxy) = (Some((font, link)), events.create_proxy());
    Self { frames, name, start, open: None, proxy, fault: None }
  }

  fn fail(&mut self, events: &ActiveEventLoop, fault: Error) {
    self.fault = Some(fault);
    events.exit();
  }
}

impl ApplicationHandler<Opened> for Client {
  fn resumed(&mut self, events: &ActiveEventLoop) {
    let Some((font, link)) = self.start.take() else { return };
    match events.create_window(attributes()) {
      Ok(window) => {
        let display = events.owned_display_handle();
        let opening = Open::new(Arc::new(window), display, font, link, self.name.take());
        open(opening, &self.proxy);
      }
      Err(fault) => self.fail(events, fault.into()),
    }
  }

  fn user_event(&mut self, events: &ActiveEventLoop, opened: Opened) {
    match opened {
      Ok(open) => {
        open.window.request_redraw();
        self.open = Some(open);
      }
      Err(fault) => self.fail(events, fault),
    }
  }

  fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
    let Some(open) = self.open.as_mut() else { return };
    match event {
      WindowEvent::CloseRequested => events.exit(),
      WindowEvent::Resized(size) => open.resize(size),
      WindowEvent::Focused(false) | WindowEvent::Occluded(true) => open.stage.away(),
      WindowEvent::ModifiersChanged(modifiers) => open.plain = plain(modifiers),
      WindowEvent::KeyboardInput { event, .. } => {
        let pressed = event.state == ElementState::Pressed;
        open.stage.key(event.physical_key, &event.logical_key, pressed, open.plain);
      }
      WindowEvent::CursorMoved { position, .. } => open.stage.point([position.x, position.y]),
      WindowEvent::CursorLeft { .. } => open.stage.leave_window(),
      WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
        open.stage.button(state == ElementState::Pressed);
      }
      WindowEvent::MouseWheel { delta, .. } => {
        let y = match delta {
          MouseScrollDelta::LineDelta(_, y) => f64::from(y),
          MouseScrollDelta::PixelDelta(position) => position.y,
        };
        if y != 0.0 {
          open.stage.wheel(y < 0.0);
        }
      }
      WindowEvent::RedrawRequested => {
        open.draw();
        if let Some(left) = self.frames.as_mut()
          && open.stage.play().playing()
        {
          *left = left.saturating_sub(1);
          if *left == 0 {
            events.exit();
            return;
          }
        }
        open.window.request_redraw();
      }
      _ => {}
    }
  }

  fn about_to_wait(&mut self, events: &ActiveEventLoop) {
    if let Some(open) = self.open.as_mut() {
      open.wake();
      events.set_control_flow(ControlFlow::wait_duration(WAKE));
    }
  }

  #[cfg(target_arch = "wasm32")]
  fn exiting(&mut self, _: &ActiveEventLoop) {
    if let Some(fault) = &self.fault {
      report(fault);
    }
  }
}

/// The icon of the pointer of the system for `cursor`.
fn icon(cursor: Cursor) -> CursorIcon {
  match cursor {
    Cursor::Default => CursorIcon::Default,
    Cursor::Text => CursorIcon::Text,
    Cursor::Hand => CursorIcon::Pointer,
  }
}

/// Says whether `modifiers` hold no Control, no Alt and no Super, so that a key types its
/// character.
fn plain(modifiers: Modifiers) -> bool {
  let held = modifiers.state();
  !(held.control_key() || held.alt_key() || held.super_key())
}

#[cfg(not(target_arch = "wasm32"))]
fn attributes() -> WindowAttributes {
  let size = winit::dpi::LogicalSize::new(1280, 800);
  Window::default_attributes().with_title("arena").with_inner_size(size)
}

#[cfg(target_arch = "wasm32")]
fn attributes() -> WindowAttributes {
  use winit::platform::web::WindowAttributesExtWebSys;
  Window::default_attributes().with_append(true)
}

/// Opens the graphics of the window at once on a system. The loop gives them to the client as an
/// event, as in a browser.
#[cfg(not(target_arch = "wasm32"))]
fn open(opening: impl Future<Output = Opened>, proxy: &EventLoopProxy<Opened>) {
  give(proxy, pollster::block_on(opening));
}

/// Opens the graphics of the window on the loop of the page, since a browser gives its graphics
/// adapter only to a future.
#[cfg(target_arch = "wasm32")]
fn open(opening: impl Future<Output = Opened> + 'static, proxy: &EventLoopProxy<Opened>) {
  let proxy = proxy.clone();
  wasm_bindgen_futures::spawn_local(async move { give(&proxy, opening.await) });
}

fn give(proxy: &EventLoopProxy<Opened>, opened: Opened) {
  // The loop closes only when the client ends, and then no window waits for its graphics.
  proxy.send_event(opened).unwrap_or_default();
}

/// Shows on the page why the client cannot run, in place of its canvas.
#[cfg(target_arch = "wasm32")]
fn report(fault: &Error) {
  let body = web_sys::window().and_then(|window| window.document()).and_then(|page| page.body());
  if let Some(body) = body {
    body.set_text_content(Some(&fault.to_string()));
  }
}

impl Open {
  async fn new(
    window: Arc<Window>,
    display: OwnedDisplayHandle,
    font: Font,
    link: Socket,
    name: Option<String>,
  ) -> Opened {
    let instance = wgpu::util::new_instance_with_webgpu_detection(
      wgpu::InstanceDescriptor::new_with_display_handle(Box::new(display)),
    )
    .await;
    let surface = instance.create_surface(Arc::clone(&window))?;
    let adapter = instance
      .request_adapter(&wgpu::RequestAdapterOptions {
        compatible_surface: Some(&surface),
        ..wgpu::RequestAdapterOptions::default()
      })
      .await?;
    let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
    let (device, queue) = adapter
      .request_device(&wgpu::DeviceDescriptor {
        required_limits: limits,
        ..wgpu::DeviceDescriptor::default()
      })
      .await?;
    let size = window.inner_size();
    let mut config = surface
      .get_default_config(&adapter, size.width.max(1), size.height.max(1))
      .ok_or(Error::Format)?;
    config.format = config.format.remove_srgb_suffix();
    if !surface.get_capabilities(&adapter).formats.contains(&config.format) {
      return Err(Error::Format);
    }
    surface.configure(&device, &config);
    let screen =
      Screen::new(Painter::new(device.clone(), queue.clone(), config.format, font), FIRST);
    let stage = Stage::new([config.width, config.height], link, name.as_deref());
    let (title, plain, cursor, clock) = (String::new(), true, Some(Cursor::Default), Clock::new());
    let played = clock.seconds();
    window.focus_window();
    Ok(Self {
      window,
      surface,
      device,
      queue,
      config,
      screen,
      stage,
      plain,
      cursor,
      title,
      clock,
      played,
    })
  }

  /// Plays a frame that the window does not draw when the play played none for [`WAKE`].
  fn wake(&mut self) {
    let now = self.clock.seconds();
    if now - self.played >= WAKE.as_secs_f64() {
      self.stage.frame(now);
      self.played = now;
    }
  }

  fn resize(&mut self, size: PhysicalSize<u32>) {
    if size.width == 0 || size.height == 0 {
      return;
    }
    self.config.width = size.width;
    self.config.height = size.height;
    self.surface.configure(&self.device, &self.config);
    self.stage.resize([size.width, size.height]);
    self.window.request_redraw();
  }

  fn draw(&mut self) {
    let frame = match self.surface.get_current_texture() {
      wgpu::CurrentSurfaceTexture::Success(frame)
      | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
      wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return,
      _ => {
        self.surface.configure(&self.device, &self.config);
        self.window.request_redraw();
        return;
      }
    };
    let target = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
    self.played = self.clock.seconds();
    let shown = self.stage.frame(self.played);
    let cursor = self.stage.cursor();
    if cursor != self.cursor {
      self.cursor = cursor;
      self.window.set_cursor_visible(cursor.is_some());
      if let Some(cursor) = cursor {
        self.window.set_cursor(icon(cursor));
      }
    }
    let size = [self.config.width, self.config.height];
    match self.stage.showing() {
      Showing::Login(login) => self.screen.login(login, size, &target),
      Showing::Lobby(lobby, hall) => self.screen.lobby(lobby, hall, size, &target),
      Showing::Creation(creation, hall) => self.screen.creation(creation, hall, size, &target),
      Showing::Play => self.screen.draw(self.stage.play().view(), &shown, &target),
      Showing::Menu(menu, roster, options) => {
        let view = self.stage.play().view();
        self.screen.menu(view, &shown, menu, (roster, options), &target);
      }
    }
    self.window.pre_present_notify();
    self.queue.present(frame);
    let title = self.stage.title();
    if title != self.title {
      say(&self.window, &title);
      self.title = title;
    }
  }
}

/// Says the state of the connection, or the creation of a room, in the title of the window.
#[cfg(not(target_arch = "wasm32"))]
fn say(window: &Window, state: &str) {
  window.set_title(state);
}

/// Says the state of the connection in the title and in the text of the page, since a browser
/// shows the title of a canvas nowhere.
#[cfg(target_arch = "wasm32")]
fn say(_: &Window, state: &str) {
  let page = web_sys::window().and_then(|window| window.document());
  if let Some(page) = page {
    page.set_title(state);
    if let Some(text) = page.get_element_by_id("state") {
      text.set_text_content(Some(state));
    }
  }
}

/// The time of the window, in seconds: from the start of the client on a system, and from the
/// start of the page in a browser.
#[cfg(not(target_arch = "wasm32"))]
struct Clock(std::time::Instant);

#[cfg(not(target_arch = "wasm32"))]
impl Clock {
  fn new() -> Self {
    Self(std::time::Instant::now())
  }

  fn seconds(&self) -> f64 {
    self.0.elapsed().as_secs_f64()
  }
}

#[cfg(target_arch = "wasm32")]
struct Clock(Option<web_sys::Performance>);

#[cfg(target_arch = "wasm32")]
impl Clock {
  fn new() -> Self {
    Self(web_sys::window().and_then(|window| window.performance()))
  }

  fn seconds(&self) -> f64 {
    self.0.as_ref().map_or(0.0, |performance| performance.now() / 1000.0)
  }
}

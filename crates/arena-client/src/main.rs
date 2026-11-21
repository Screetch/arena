//! The window of the client: it moves the events of the window to the play, draws each frame at
//! the time of the window, and says the state of the connection in its title.
//!
//! On a system, `arena-client [--server <url>] [--frames <n>]` plays on the server at the URL, by
//! default `ws://127.0.0.1:7800`, and ends after n frames played on the server, as the gate does
//! under a virtual display. In a browser, the window is a canvas that the page sizes, and wgpu
//! draws with WebGPU, else with WebGL2.

use std::sync::Arc;

use arena_client::font;
#[cfg(target_arch = "wasm32")]
use arena_client::online::Transport;
use arena_client::paint::Painter;
use arena_client::play::Play;
use arena_client::screen::Screen;
use arena_sim::map::FIRST;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy, OwnedDisplayHandle};
use winit::window::{Window, WindowAttributes, WindowId};

#[cfg(not(target_arch = "wasm32"))]
type Font = font::SystemFont;
#[cfg(target_arch = "wasm32")]
type Font = font::CanvasFont;

#[cfg(not(target_arch = "wasm32"))]
type Link = arena_client::online::Socket;
#[cfg(target_arch = "wasm32")]
type Link = Unready;

/// The graphics of the window, or why they cannot draw.
type Opened = Result<Open, Error>;

#[derive(Debug, thiserror::Error)]
enum Error {
  #[cfg(not(target_arch = "wasm32"))]
  #[error("the client takes --server <url> and --frames <n>, each with its value")]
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
  start: Option<(Font, Link)>,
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
  play: Play<Link>,
  title: String,
  clock: Clock,
}

/// The command line of the client of a system.
#[cfg(not(target_arch = "wasm32"))]
struct Arguments {
  server: String,
  frames: Option<u32>,
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Error> {
  let Arguments { server, frames } = arguments(&std::env::args().skip(1).collect::<Vec<_>>())?;
  let font = Font::find()?;
  eprintln!("arena draws its characters with the font {}", font.name());
  eprintln!("arena plays on the server at {server}");
  let events = EventLoop::with_user_event().build()?;
  let mut client = Client::new(&events, frames, font, Link::new(&server));
  events.run_app(&mut client)?;
  client.fault.map_or(Ok(()), Err)
}

#[cfg(not(target_arch = "wasm32"))]
fn arguments(words: &[String]) -> Result<Arguments, Error> {
  use tokio_tungstenite::tungstenite::client::IntoClientRequest;
  let server = format!("ws://127.0.0.1:{}", arena_protocol::PORT);
  let mut arguments = Arguments { server, frames: None };
  let mut words = words.iter();
  while let Some(flag) = words.next() {
    let value = words.next().ok_or(Error::Usage)?;
    match flag.as_str() {
      "--frames" => arguments.frames = Some(value.parse()?),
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
      let client = Client::new(&events, None, font, Unready::default());
      events.spawn_app(client);
    }
    Err(fault) => report(&fault),
  }
}

/// The web client has no transport to a server yet: each try to connect fails at once, and the
/// title of the page says why.
#[cfg(target_arch = "wasm32")]
#[derive(Default)]
struct Unready(Vec<arena_client::online::Heard>);

#[cfg(target_arch = "wasm32")]
impl Transport for Unready {
  fn open(&mut self) {
    let why = "the web client has no transport to a server yet".to_owned();
    self.0.push(arena_client::online::Heard::Closed(why));
  }

  fn send(&mut self, _: Vec<u8>) {}

  fn heard(&mut self) -> Vec<arena_client::online::Heard> {
    std::mem::take(&mut self.0)
  }
}

impl Client {
  fn new(events: &EventLoop<Opened>, frames: Option<u32>, font: Font, link: Link) -> Self {
    let (start, proxy) = (Some((font, link)), events.create_proxy());
    Self { frames, start, open: None, proxy, fault: None }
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
        open(Open::new(Arc::new(window), display, font, link), &self.proxy);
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
      WindowEvent::KeyboardInput { event, .. } => {
        open.play.key(&event.logical_key, event.state == ElementState::Pressed);
      }
      WindowEvent::CursorMoved { position, .. } => open.play.point([position.x, position.y]),
      WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
        open.play.button(state == ElementState::Pressed);
      }
      WindowEvent::MouseWheel { delta, .. } => {
        let y = match delta {
          MouseScrollDelta::LineDelta(_, y) => f64::from(y),
          MouseScrollDelta::PixelDelta(position) => position.y,
        };
        if y != 0.0 {
          open.play.wheel(y < 0.0);
        }
      }
      WindowEvent::RedrawRequested => {
        open.draw();
        if let Some(left) = self.frames.as_mut()
          && open.play.connected()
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

  #[cfg(target_arch = "wasm32")]
  fn exiting(&mut self, _: &ActiveEventLoop) {
    if let Some(fault) = &self.fault {
      report(fault);
    }
  }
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
  async fn new(window: Arc<Window>, display: OwnedDisplayHandle, font: Font, link: Link) -> Opened {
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
    let play = Play::new([config.width, config.height], link);
    let title = String::new();
    window.focus_window();
    Ok(Self { window, surface, device, queue, config, screen, play, title, clock: Clock::new() })
  }

  fn resize(&mut self, size: PhysicalSize<u32>) {
    if size.width == 0 || size.height == 0 {
      return;
    }
    self.config.width = size.width;
    self.config.height = size.height;
    self.surface.configure(&self.device, &self.config);
    self.play.resize([size.width, size.height]);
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
    let sprites = self.play.frame(self.clock.seconds());
    self.screen.draw(self.play.view(), &sprites, &target);
    self.window.pre_present_notify();
    self.queue.present(frame);
    let title = self.play.title();
    if title != self.title {
      self.window.set_title(&title);
      self.title = title;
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

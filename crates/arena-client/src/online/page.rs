//! The transport of the web client: the WebSocket of the page, whose events the browser gives
//! between two frames, so that a frame never waits for the network.

use std::cell::RefCell;
use std::mem;
use std::rc::Rc;

use arena_protocol::PORT;
use js_sys::{ArrayBuffer, Uint8Array};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{BinaryType, CloseEvent, DomException, MessageEvent, UrlSearchParams, WebSocket};

use super::{Heard, Transport};

/// A WebSocket of the page to the server at a URL, as `ws://127.0.0.1:7800`.
pub struct Socket {
  url: String,
  /// What the open connection gives.
  heard: Rc<RefCell<Vec<Heard>>>,
  connection: Option<Connection>,
}

/// An open WebSocket, and the handlers that the browser calls with its events. A drop takes the
/// handlers off and closes it, so its events come no more.
struct Connection {
  socket: WebSocket,
  _opened: Closure<dyn FnMut()>,
  _message: Closure<dyn FnMut(MessageEvent)>,
  _closed: Closure<dyn FnMut(CloseEvent)>,
}

impl Socket {
  /// The socket to the server at `url`. It opens no connection before [`Transport::open`].
  pub fn new(url: &str) -> Self {
    Self { url: url.to_owned(), heard: Rc::default(), connection: None }
  }

  /// The socket to the server that the page names: the parameter `server` of its address, as
  /// `?server=ws://10.0.0.2:7800`, else the host of the page at [`PORT`].
  pub fn page() -> Self {
    // A page always reads its own address, so the location fails only in a worker, which gives no
    // window: the client then tries 127.0.0.1, and its title says when that fails.
    let location = web_sys::window().map(|window| window.location());
    let search = location.as_ref().and_then(|location| location.search().ok());
    let named = search.and_then(|search| UrlSearchParams::new_with_str(&search).ok());
    let host = location.and_then(|location| location.hostname().ok());
    let host = host.filter(|host| !host.is_empty()).unwrap_or_else(|| "127.0.0.1".to_owned());
    let url = named.and_then(|named| named.get("server"));
    Self::new(&url.unwrap_or_else(|| format!("ws://{host}:{PORT}")))
  }
}

impl Transport for Socket {
  fn open(&mut self) {
    self.connection = None;
    self.heard = Rc::default();
    match WebSocket::new(&self.url) {
      Ok(socket) => self.connection = Some(Connection::new(socket, &self.heard)),
      Err(fault) => {
        let why = fault
          .dyn_into::<DomException>()
          .map_or_else(|fault| format!("{fault:?}"), |fault| fault.message());
        let why = format!("the page cannot open a WebSocket to {}: {why}", self.url);
        self.heard.borrow_mut().push(Heard::Closed(why));
      }
    }
  }

  fn close(&mut self) {
    self.connection = None;
    self.heard = Rc::default();
  }

  fn send(&mut self, bytes: Vec<u8>) {
    if let Some(connection) = &self.connection {
      // A send fails only before the connection opens, and the client sends nothing then. After
      // the connection ends, the browser drops the bytes, and the event Closed tells the end.
      connection.socket.send_with_u8_array(&bytes).unwrap_or_default();
    }
  }

  fn heard(&mut self) -> Vec<Heard> {
    mem::take(&mut *self.heard.borrow_mut())
  }
}

impl Connection {
  fn new(socket: WebSocket, heard: &Rc<RefCell<Vec<Heard>>>) -> Self {
    socket.set_binary_type(BinaryType::Arraybuffer);
    let tell = Rc::clone(heard);
    let opened = Closure::<dyn FnMut()>::new(move || tell.borrow_mut().push(Heard::Opened));
    let tell = Rc::clone(heard);
    let message = Closure::new(move |event: MessageEvent| {
      // The protocol sends no text, and only a binary message gives an ArrayBuffer.
      if let Ok(bytes) = event.data().dyn_into::<ArrayBuffer>() {
        tell.borrow_mut().push(Heard::Message(Uint8Array::new(&bytes).to_vec()));
      }
    });
    let tell = Rc::clone(heard);
    let url = socket.url();
    let closed = Closure::new(move |event: CloseEvent| {
      tell.borrow_mut().push(Heard::Closed(ended(&url, &event)));
    });
    socket.set_onopen(Some(opened.as_ref().unchecked_ref()));
    socket.set_onmessage(Some(message.as_ref().unchecked_ref()));
    socket.set_onclose(Some(closed.as_ref().unchecked_ref()));
    Self { socket, _opened: opened, _message: message, _closed: closed }
  }
}

impl Drop for Connection {
  fn drop(&mut self) {
    self.socket.set_onopen(None);
    self.socket.set_onmessage(None);
    self.socket.set_onclose(None);
    // A close with no code throws nothing.
    self.socket.close().unwrap_or_default();
  }
}

/// Why a connection ended. A browser hides why a connection failed, and gives only its code, as
/// 1006 when no server answers.
fn ended(url: &str, event: &CloseEvent) -> String {
  if event.was_clean() {
    "the server ended the connection".to_owned()
  } else {
    format!("the connection to {url} broke with the code {}", event.code())
  }
}

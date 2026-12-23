//! Pool, the mesh's window: the Pool page ([`PoolPage`]) alone, scrolled. It runs as `links`
//! (`/bin/pool` is the mesh's program) and opens as `pool` too. While it shows it says so
//! ([`Request::Link`] `open`), at its first size, every [`RENEW`] ms after and when it takes the
//! focus: that starts the pool if it is not running, so the links and figures this profile keeps
//! show at once, and the pool sends its snapshots here until a while after the last such word.

use std::mem;

use uiwire::{Event, Frame, Node, Request};

use super::{NARROW, PoolPage};

/// The ms between two words that the window shows.
pub const RENEW: u32 = 20_000;

/// Pool's window: the page, the window's width, the page's nodes last framed, the requests
/// since, and whether it has started.
#[derive(Debug, Default)]
pub struct Links {
    pub pool: PoolPage,
    width: u16,
    shown: Vec<Node>,
    requests: Vec<Request>,
    started: bool,
}

impl Links {
    /// Says the window shows.
    fn open(&mut self) {
        self.requests.push(Request::Link { what: "open".into() });
    }

    /// Handles one event; whether the window changed (every Change does: the desktop sends the
    /// next one once a frame comes).
    pub fn event(&mut self, ev: &Event) -> bool {
        self.pool.event(ev, &mut self.requests);
        match ev {
            Event::Resize { w, .. } => {
                self.width = *w;
                if !self.started {
                    self.started = true;
                    self.requests.push(Request::Timer { ms: RENEW });
                    self.open();
                }
            }
            // Back from where no tick came (minimized, or under another app on a phone), it
            // takes the focus: said then too, the page is fresh at once.
            Event::Tick { .. } | Event::Focus { on: true } => self.open(),
            _ => {}
        }
        // Its first nodes are a change from none: the first event brings a frame.
        let nodes = self.pool.nodes(self.width >= NARROW);
        let edit = matches!(ev, Event::Change { .. });
        let changed = edit || !self.requests.is_empty() || nodes != self.shown;
        self.shown = nodes;
        changed
    }

    /// The window now, with the requests since the last frame.
    pub fn frame(&mut self) -> Frame {
        let requests = mem::take(&mut self.requests);
        let col = Node::Col { id: 0, gap: 10, children: self.shown.clone() };
        let nodes = vec![Node::Scroll { id: 0, children: vec![col] }];
        Frame { seq: 0, title: "Pool".into(), requests, nodes }
    }
}

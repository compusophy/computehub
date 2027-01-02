//! compusophyOS's mesh, the desktop's side: tabs linked tab to tab share one job on every core
//! of every device. What only the page can do lives here, kept small (it ships with the boot):
//! the links (WebRTC, [`platform::Ctl::link`]), the posts it asks for (pairing's, a shared
//! model's to its local server), the workers (kernel processes on consoles of their own, owned by
//! no window ([`OWNER`]) and given no files) and the pinned keys in storage. Everything else, the queue, work stealing, receipts, pairing and what
//! tabs say to each other, is the pool program (`/bin/pool`), started the first time something
//! needs it and told everything as [`uiwire::relay`] frames on its console, which it answers the
//! same way.

#![forbid(unsafe_code)]

use kernel::{Kernel, Spawn, wire};
use platform::{Ctl, Event as Heard};
use uiwire::Request;
use uiwire::relay::{Frame, to_desk, to_pool};
use vfs::Vfs;

/// The kernel owner of the pool and its workers: no window.
pub const OWNER: u32 = u32::MAX - 7;
/// Stream ids from here up are the pool's posts.
pub const FIRST: u32 = 0x6d65_0000;
/// How a device linked for good starts its line in the kept pins (the pool's `hub`), and how
/// the line that keeps the profile's own key does: there from the first time a description of
/// its links says the key.
pub const BOND: &str = "bond ";
pub const KEY: &str = "key ";

/// The relay: the pool's pid and whether it reads frames yet, frames waiting for it, its output
/// short of a frame, posts and fetches in flight (their stream ids), its links, the workers, the
/// process watching, when the pool wants waking, where this profile keeps the mesh, and whether
/// its links were looked for since it loaded.
#[derive(Default)]
pub struct Relay {
    pid: Option<u32>,
    ready: bool,
    queue: Vec<u8>,
    buf: Vec<u8>,
    posts: Vec<u32>,
    /// The pool's links, each as the pool numbers it and as the page knows it, and the last
    /// number given to the page. A pool numbers its links from 1, and so does the next one
    /// after it ended; the page is given numbers of the relay's own, none twice, so whatever a
    /// closed link still says or does there is no other link's, and the news of a link the
    /// pool does not hold is told to no one.
    links: Vec<(u32, u32)>,
    last_link: u32,
    workers: Vec<u32>,
    watcher: u32,
    wake: Option<f64>,
    prefix: String,
    looked: bool,
}

impl Relay {
    /// This profile's mesh, kept under `prefix`.
    pub fn load(&mut self, prefix: &str) {
        *self = Relay { prefix: prefix.into(), ..Relay::default() };
    }

    fn tell(&mut self, op: u8, a: u32, b: u32, data: Vec<u8>, now: f64) {
        Frame { op, a, b, now: now as u64 as u32, data }.put(&mut self.queue);
    }

    /// Whether stream `id` is a pool's post.
    pub fn streams(&self, id: u32) -> bool {
        self.posts.contains(&id)
    }

    /// Process `pid` asked for `r`: Pair (from Pool's window alone) as its code, Measure,
    /// Job as its program's name, then its chunks, a line each; Ask its question, Serve its URL;
    /// Test; Link what it asks; Memory; Colony what it asks.
    pub fn ask(&mut self, pid: u32, r: &Request, now: f64) {
        let (kind, mut data) = match r {
            Request::Pair { code } => (1, code.clone()),
            Request::Measure => (2, String::new()),
            Request::Job { name, .. } => (3, name.clone()),
            Request::Ask { text } => (4, text.clone()),
            Request::Serve { url } => (5, url.clone()),
            Request::Test => (6, String::new()),
            Request::Link { what } => (7, what.clone()),
            Request::Memory => (8, String::new()),
            Request::Colony { what } => (9, what.clone()),
            // Only to a pool that runs: with none, no linked device has shared anything, and
            // writing code starts none.
            Request::Near { text } if self.pid.is_some() => (10, text.clone()),
            _ => return,
        };
        if let Request::Job { chunks, .. } = r {
            for c in chunks {
                data.push('\n');
                data.push_str(c);
            }
        }
        self.tell(to_pool::ASK, pid, kind, data.into_bytes(), now);
    }

    /// The page's news for the mesh: links (told under the pool's number for each; of one the
    /// pool does not hold, nothing), the posts' and fetches' answers, the storage quota (for a
    /// pool that runs).
    pub fn heard(&mut self, ev: Heard, now: f64) {
        let mut link = 0;
        if let Heard::Signal { id, .. }
        | Heard::Linked { id }
        | Heard::LinkData { id, .. }
        | Heard::Unlinked { id } = &ev
        {
            let Some(i) = self.links.iter().position(|l| l.1 == *id) else { return };
            link = match ev {
                Heard::Unlinked { .. } => self.links.swap_remove(i).0,
                _ => self.links.get(i).map_or(0, |l| l.0),
            };
        }
        let (op, a, b, data) = match ev {
            Heard::Signal { sdp, .. } => (to_pool::SIGNAL, link, 0, sdp.into_bytes()),
            Heard::Linked { .. } => (to_pool::LINKED, link, 0, vec![]),
            Heard::LinkData { data, .. } => (to_pool::DATA, link, 0, data),
            Heard::Unlinked { .. } => (to_pool::UNLINKED, link, 0, vec![]),
            // (For the pool that asked: with none running, it would start one.)
            Heard::Estimated { .. } if self.pid.is_none() => return,
            Heard::Estimated { quota_mb } => (to_pool::QUOTA, quota_mb, 0, vec![]),
            Heard::Chunk { id, data } => (to_pool::PART, id - FIRST, 0, data),
            Heard::StreamEnd { id, status, .. } => {
                self.posts.retain(|p| *p != id);
                (to_pool::HTTP, id - FIRST, status.into(), vec![])
            }
            Heard::Fetched { id, result } => {
                self.posts.retain(|p| *p != id);
                let (status, body) = result.map_or_else(|e| (0, e.into_bytes()), |b| (200, b));
                (to_pool::HTTP, id - FIRST, status, body)
            }
            _ => return,
        };
        self.tell(op, a, b, data, now);
    }

    /// Hands the pool what waits for it (starting it if need be), carries out what it asks,
    /// passes it the workers' output and ends; when to come back (ms).
    pub fn pump(
        &mut self,
        ctl: &mut Ctl,
        k: &mut Kernel,
        vfs: &Vfs,
        watcher: Option<u32>,
    ) -> Option<u32> {
        let now = ctl.monotonic_ms();
        if self.wake.is_some_and(|t| now >= t) {
            self.wake = None;
            self.tell(to_pool::TICK, 0, 0, vec![], now);
        }
        // A profile with devices linked for good starts the pool at once: they find each other
        // again whenever both are open. So does one whose loom is let loose (the pool's line
        // `loom <cores> on`, or `on public` where it joins the public loom): it goes on with
        // no window open, from the moment the page loads.
        if !self.looked {
            self.looked = true;
            let kept = ctl.storage_get(&self.pins()).unwrap_or_default();
            // Line by line: `str::contains` would ship a substring searcher in the boot.
            let loose = |l: &str| {
                l.starts_with("loom ") && (l.ends_with(" on") || l.ends_with(" on public"))
            };
            if kept.split('\n').any(|l| l.starts_with(BOND) || loose(l)) {
                self.tell(to_pool::TICK, 0, 0, vec![], now);
            }
        }
        let watcher = watcher.unwrap_or(0);
        if self.pid.is_some() && watcher != self.watcher {
            self.watcher = watcher;
            self.tell(to_pool::WATCH, watcher, 0, vec![], now);
        }
        let mut i = 0;
        while let Some(&w) = self.workers.get(i) {
            let out = k.take_output(w);
            if !out.is_empty() {
                self.tell(to_pool::OUT, w, 0, out, now);
            }
            if k.reap(w).is_some() {
                self.workers.remove(i);
                self.tell(to_pool::GONE, w, 0, vec![], now);
            } else {
                i += 1;
            }
        }
        if self.pid.is_none() && !self.queue.is_empty() {
            // The device first: cores, RAM, a GPU, touch; the agent; the keys pinned.
            let (hw, dev) = (platform::hardware(), platform::device());
            let mut info = String::new();
            for n in [hw.cores.into(), hw.ram_mb, hw.gpu.into(), dev.touch.into()] {
                push_num(&mut info, n);
                info.push(' ');
            }
            let pins = ctl.storage_get(&self.pins()).unwrap_or_default();
            let tape = ctl.storage_get(&self.tape()).unwrap_or_default();
            info = [&info, "\n", &dev.agent, "\n", &pins, "\n", &tape].concat();
            let queue = core::mem::take(&mut self.queue);
            self.tell(to_pool::INFO, 0, 0, info.into_bytes(), now);
            self.queue.extend(queue);
            self.pid = self.spawn(k, vfs, "pool", "");
            (self.watcher, self.ready) = (0, false);
            // Only a pool that started is told the quota: for one that could not (a page not
            // isolated, every process taken) the answer would be news that tries it again.
            if self.pid.is_some() {
                ctl.estimate();
            }
        }
        let Some(pid) = self.pid else {
            self.queue.clear();
            return None;
        };
        self.buf.extend(k.take_output(pid));
        while let Some((f, used)) = Frame::take(&self.buf) {
            self.buf.drain(..used);
            self.ready = true;
            self.act(f, ctl, k, vfs, now);
        }
        if k.reap(pid).is_some() {
            // The pool ended: its workers too, and what it asked of the page, its links (the
            // device at the far end of one would else go on talking to no one, and start the
            // pool again) and its posts; the next ask starts it again.
            self.workers.drain(..).for_each(|w| k.kill(w, wire::KILLED));
            self.links.iter().for_each(|l| ctl.unlink(l.1));
            self.posts.iter().for_each(|&id| ctl.abort(id));
            (self.links, self.posts) = (Vec::new(), Vec::new());
            (self.pid, self.buf, self.wake) = (None, Vec::new(), None);
        } else if self.ready && !self.queue.is_empty() {
            k.input(pid, &core::mem::take(&mut self.queue));
        }
        self.wake.map(|t| (t - now).clamp(0.0, 6e4) as u32)
    }

    fn pins(&self) -> String {
        [&self.prefix, ".pins"].concat()
    }

    /// The key of what this profile holds of the loom's public tape: apart from the pins, so
    /// that storage with no room for it still keeps the linked devices.
    fn tape(&self) -> String {
        [&self.prefix, ".tape"].concat()
    }

    /// The page's number for the pool's link `a`, if the pool holds it.
    fn link(&self, a: u32) -> Option<u32> {
        self.links.iter().find(|l| l.0 == a).map(|l| l.1)
    }

    /// Closes the pool's link `a`, if it holds it: the pool hears no more of it.
    fn unlink(&mut self, a: u32, ctl: &mut Ctl) {
        if let Some(i) = self.links.iter().position(|l| l.0 == a) {
            ctl.unlink(self.links.swap_remove(i).1);
        }
    }

    /// Starts `/bin/<name>` (with `arg`, if any) on a console of its own.
    fn spawn(&self, k: &mut Kernel, vfs: &Vfs, name: &str, arg: &str) -> Option<u32> {
        k.set_owner(OWNER);
        let program = kernel::program(vfs, &["/bin/", name].concat()).ok()?;
        let argv = [name, arg].into_iter().filter(|a| !a.is_empty()).map(String::from).collect();
        let (cwd, tty, stdout, roots) = ("/".into(), Some((80, 4)), wire::Stdout::Console, vec![]);
        k.spawn(Spawn { argv, program, cwd, tty, stdout, roots }).ok()
    }

    fn act(&mut self, f: Frame, ctl: &mut Ctl, k: &mut Kernel, vfs: &Vfs, now: f64) {
        let text = String::from_utf8_lossy(&f.data).into_owned();
        match f.op {
            to_desk::LINK => {
                let offer = Some(text).filter(|o| !o.is_empty());
                // The certificate kept for this profile is its own to go on with only if its
                // pins say its key. Where the certificate is kept an erase does not reach: with
                // the pins gone (a reset; a profile erased, another come by its number) a new
                // one is made in its place, and the device is no longer who it was.
                let pins = ctl.storage_get(&self.pins()).unwrap_or_default();
                let kept = pins.split('\n').any(|l| l.starts_with(KEY));
                // (A number the pool gives again: the link it was goes first.)
                self.unlink(f.a, ctl);
                self.last_link += 1;
                self.links.push((f.a, self.last_link));
                ctl.link(self.last_link, &[&self.prefix, ".cert"].concat(), kept, offer);
            }
            to_desk::ACCEPT => _ = self.link(f.a).map(|id| ctl.accept(id, text)),
            to_desk::SEND => _ = self.link(f.a).map(|id| ctl.link_send(id, f.data)),
            to_desk::UNLINK => self.unlink(f.a, ctl),
            to_desk::POST | to_desk::FETCH => {
                let id = FIRST + (f.a & 0xffff);
                match (f.op, text.split_once('\n')) {
                    // text/plain: a simple request, which a local server needs no preflight for.
                    (to_desk::POST, Some((url, body))) => {
                        let plain = vec![("content-type", "text/plain".into())];
                        ctl.stream(id, url, plain, body.as_bytes().to_vec())
                    }
                    (to_desk::POST, None) => return,
                    _ => ctl.fetch(id, &text),
                }
                self.posts.push(id);
            }
            to_desk::SPAWN => {
                for _ in 0..f.a.min(64) {
                    // A program's name is a lowercase word: never a path.
                    let word = !text.is_empty() && text.bytes().all(|b| b.is_ascii_lowercase());
                    let pid = if word { self.spawn(k, vfs, &text, "work") } else { None };
                    self.workers.extend(pid);
                    self.tell(to_pool::SPAWNED, pid.unwrap_or(0), 0, vec![], now);
                }
            }
            to_desk::FEED if self.workers.contains(&f.a) => k.input(f.a, &f.data),
            to_desk::KILL if self.workers.contains(&f.a) => k.kill(f.a, wire::KILLED),
            to_desk::TELL => k.post_event(f.a, &f.data),
            to_desk::PINS => ctl.storage_set(&self.pins(), &text),
            to_desk::TAPE => ctl.storage_set(&self.tape(), &text),
            to_desk::WAKE => self.wake = Some(now + f64::from(f.a)),
            _ => {}
        }
    }
}

/// `n` in decimal after `out`, without the formatting machinery.
fn push_num(out: &mut String, n: u32) {
    if n >= 10 {
        push_num(out, n / 10);
    }
    out.push(char::from(b'0' + (n % 10) as u8));
}

#[cfg(test)]
mod tests;

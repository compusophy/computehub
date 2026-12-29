//! `tab`: a page in a headless Chrome, driven over its debugging port. Development only, never
//! shipped. It loads a page, sets a line of its storage, presses a key and reads the marks the
//! page left (`performance.mark`, which the OS leaves with `?debug`: its first frame, each
//! frame, a link's life). So a runner on another network can be a stranger's tab, and a build
//! can be shown to boot in a real browser.
//!
//! Whoever runs this starts the browser:
//! `chrome --headless=new --remote-debugging-port=9222 --user-data-dir=DIR about:blank`
//! (`TAB_PORT`: another port).
//!
//! - `tab boot URL`: loads URL and waits for its first frame; fails without one.
//! - `tab stranger URL SECONDS`: a guest's tab that joins the public loom (by the line a tab
//!   keeps once its person switches that on), then for SECONDS says each link's marks as they
//!   come: the kinds of address it found (never an address), the states it went through,
//!   whether it opened. Ends with 0 once a link opened and 2 if none did, which is a finding
//!   and no fault of the build; 1 is a fault (no browser, no first frame, no sign-in).
//!
//! The one line here that is not Rust is the expression that reads the marks ([`MARKS`]): the
//! debugging protocol has no word for them.

#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// The port the browser listens on for its debugger, unless `TAB_PORT` names another.
const PORT: u16 = 9222;
/// Every mark the page has left, in order, a space between.
const MARKS: &str = "performance.getEntriesByType('mark').map(e=>e.name).join(' ')";
/// The line a profile keeps while its loom is let loose and joined to the public one
/// (`programs/pool`, `loom_lines`), and the keys it may be kept under in a browser no one has
/// signed in to: the first profile made there is the guest's, and one made before profiles
/// were has no number.
const PINS: ([&str; 2], &str) =
    (["compusophy.1.mesh.pins", "compusophy.mesh.pins"], "loom - on public");
/// The longest message taken from the browser.
const MOST: u64 = 64 << 20;

fn said(e: std::io::Error) -> String {
    e.to_string()
}

/// The browser's debugger, speaking to one page.
struct Tab {
    sock: TcpStream,
    calls: u32,
}

impl Tab {
    /// Finds the browser's page and opens its debugger: a WebSocket, asked for as RFC 6455 says.
    fn open() -> Result<Tab, String> {
        let port = std::env::var("TAB_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(PORT);
        let at = ("127.0.0.1", port);
        // The pages the browser lists (it keeps the connection: what came before it fell
        // silent is the list).
        let listed = || -> Result<String, String> {
            let none = |e| format!("no browser listens on port {port}: {e}");
            let mut list = TcpStream::connect(at).map_err(none)?;
            list.set_read_timeout(Some(Duration::from_secs(3))).map_err(said)?;
            let ask = format!("GET /json/list HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n");
            list.write_all(ask.as_bytes()).map_err(said)?;
            let (mut pages, mut some) = (Vec::new(), [0; 4096]);
            while let Ok(n @ 1..) = list.read(&mut some) {
                pages.extend_from_slice(&some[..n]);
            }
            Ok(String::from_utf8_lossy(&pages).into_owned())
        };
        // The first that is a page (an extension's has another type): its debugger's path
        // comes after its type. A browser just started takes a while to listen, and to have one.
        let path = |pages: &str| -> Option<String> {
            let page = pages.find("\"type\": \"page\"").and_then(|at| pages.get(at..))?;
            let path = page.find("/devtools/page/").and_then(|at| page.get(at..))?;
            Some(path.chars().take_while(|c| *c != '"').collect())
        };
        let until = Instant::now() + Duration::from_secs(45);
        let path = loop {
            match listed().map(|pages| path(&pages)) {
                Ok(Some(path)) => break path,
                Ok(None) if Instant::now() > until => {
                    return Err("the browser shows no page".into());
                }
                Err(why) if Instant::now() > until => return Err(why),
                _ => std::thread::sleep(Duration::from_millis(500)),
            }
        };
        let mut sock = TcpStream::connect(at).map_err(said)?;
        let ask = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\n\
             Connection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
             Sec-WebSocket-Version: 13\r\n\r\n"
        );
        sock.write_all(ask.as_bytes()).map_err(said)?;
        sock.set_read_timeout(Some(Duration::from_secs(30))).map_err(said)?;
        let (mut head, mut byte) = (Vec::new(), [0]);
        while !head.ends_with(b"\r\n\r\n") && head.len() < 4096 {
            sock.read_exact(&mut byte).map_err(said)?;
            head.push(byte[0]);
        }
        if !head.starts_with(b"HTTP/1.1 101") {
            return Err(format!("the debugger refused: {}", String::from_utf8_lossy(&head)));
        }
        Ok(Tab { sock, calls: 0 })
    }

    /// Sends one frame: text (`0x1`) or a pong (`0xA`), masked as a client's must be.
    fn send(&mut self, kind: u8, body: &[u8]) -> Result<(), String> {
        const MASK: [u8; 4] = [0x13, 0x57, 0x9b, 0xdf];
        let mut frame = vec![0x80 | kind];
        match body.len() {
            n @ 0..=125 => frame.push(0x80 | n as u8),
            n @ 126..=0xffff => {
                frame.extend([&[0x80 | 126][..], &(n as u16).to_be_bytes()].concat())
            }
            n => frame.extend([&[0x80 | 127][..], &(n as u64).to_be_bytes()].concat()),
        }
        frame.extend(MASK);
        frame.extend(body.iter().enumerate().map(|(i, b)| b ^ MASK[i % 4]));
        self.sock.write_all(&frame).map_err(said)
    }

    /// The next whole message of text: its frames joined, a ping answered on the way.
    fn message(&mut self) -> Result<String, String> {
        let mut whole = Vec::new();
        loop {
            let mut take = |n: usize| -> Result<Vec<u8>, String> {
                let mut bytes = vec![0; n];
                self.sock.read_exact(&mut bytes).map_err(said)?;
                Ok(bytes)
            };
            let head = take(2)?;
            let (last, kind, masked) = (head[0] & 0x80 != 0, head[0] & 0x0f, head[1] & 0x80 != 0);
            let len = match head[1] & 0x7f {
                126 => take(2)?.iter().fold(0, |n, b| n << 8 | u64::from(*b)),
                127 => take(8)?.iter().fold(0, |n, b| n << 8 | u64::from(*b)),
                n => n.into(),
            };
            if len > MOST {
                return Err(format!("a message of {len} bytes"));
            }
            let mask = if masked { take(4)? } else { vec![0; 4] };
            let mut body = take(len as usize)?;
            body.iter_mut().enumerate().for_each(|(i, b)| *b ^= mask[i % 4]);
            match kind {
                0x8 => return Err("the browser closed the debugger".into()),
                0x9 => self.send(0xa, &body)?,
                0xa => {}
                _ => {
                    whole.extend(body);
                    if last {
                        return Ok(String::from_utf8_lossy(&whole).into_owned());
                    }
                }
            }
        }
    }

    /// Calls `method` of the debugging protocol with `params` (JSON): its reply, as it came.
    fn call(&mut self, method: &str, params: &str) -> Result<String, String> {
        self.calls += 1;
        let id = self.calls;
        let ask = format!("{{\"id\":{id},\"method\":\"{method}\",\"params\":{params}}}");
        self.send(0x1, ask.as_bytes())?;
        let mine = format!("{{\"id\":{id},");
        loop {
            // (What is not the reply is an event, which nothing here waits for.)
            let reply = self.message()?;
            match reply.strip_prefix(&mine) {
                Some(rest) if rest.starts_with("\"error\"") => {
                    return Err(format!("{method}: {reply}"));
                }
                Some(_) => return Ok(reply),
                None => {}
            }
        }
    }

    /// The marks the page has left so far.
    fn marks(&mut self) -> Result<Vec<String>, String> {
        let ask = format!("{{\"expression\":\"{MARKS}\",\"returnByValue\":true}}");
        let reply = self.call("Runtime.evaluate", &ask)?;
        let value = reply.split_once("\"value\":\"").map_or("", |v| v.1);
        let value = value.split('"').next().unwrap_or_default();
        Ok(value.split(' ').filter(|m| !m.is_empty()).map(String::from).collect())
    }

    /// Loads `url` (or the page again, for none) and waits for its first frame.
    fn load(&mut self, url: Option<&str>) -> Result<(), String> {
        match url {
            Some(url) => self.call("Page.navigate", &format!("{{\"url\":\"{url}\"}}"))?,
            None => self.call("Page.reload", "{}")?,
        };
        let until = Instant::now() + Duration::from_secs(60);
        // (A mark of the page before may still be read while the new one loads: a pause first.)
        std::thread::sleep(Duration::from_secs(2));
        while !self.marks().is_ok_and(|m| m.iter().any(|m| m == "first-frame")) {
            if Instant::now() > until {
                return Err("the page drew no first frame in a minute".into());
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        Ok(())
    }

    /// Presses and lets go of Enter.
    fn enter(&mut self) -> Result<(), String> {
        const KEY: &str = "\"key\":\"Enter\",\"code\":\"Enter\",\"windowsVirtualKeyCode\":13";
        self.call(
            "Input.dispatchKeyEvent",
            &format!("{{\"type\":\"keyDown\",{KEY},\"text\":\"\\r\"}}"),
        )?;
        self.call("Input.dispatchKeyEvent", &format!("{{\"type\":\"keyUp\",{KEY}}}")).map(|_| ())
    }
}

/// What a link's mark says, for a person: `None` for a mark that is no link's.
fn link(mark: &str) -> Option<String> {
    let mut parts = mark.split(':');
    let (kind, id) = (parts.next()?, parts.next()?);
    let letter = parts.next().and_then(|n| n.parse::<u8>().ok()).map_or('?', char::from);
    let what = match (kind, letter) {
        ("link", '\0') => "made, offering",
        ("link", _) => "made, answering",
        ("candidate", 'h') => "found a host address",
        ("candidate", 's') => "found its address as a STUN server sees it (srflx)",
        ("candidate", 'p') => "found an address by the other's word (prflx)",
        ("candidate", 'r') => "found a relay's address",
        ("candidate", _) => "found an address of a kind unknown",
        ("ice", 'e') => "checking",
        ("ice", 'n') => "connected",
        ("ice", 'm') => "completed",
        ("ice", 'i') => "failed",
        ("ice", 's') => "disconnected",
        ("ice", 'o') => "closed",
        ("ice", _) => "in a state unknown",
        ("linked", _) => "OPEN: bytes cross",
        ("unlinked", _) => "gone",
        _ => return None,
    };
    Some(format!("link {id}: {what}"))
}

fn boot(url: &str) -> Result<u8, String> {
    let mut tab = Tab::open()?;
    tab.call("Page.enable", "{}")?;
    tab.load(Some(url))?;
    println!("first frame; {} marks", tab.marks()?.len());
    Ok(0)
}

fn stranger(url: &str, seconds: u64) -> Result<u8, String> {
    let origin: String = url.split('/').take(3).collect::<Vec<_>>().join("/");
    let mut tab = Tab::open()?;
    tab.call("Page.enable", "{}")?;
    tab.call("DOMStorage.enable", "{}")?;
    // The page once, so that its storage is there; the line; the page again, which reads it.
    tab.load(Some(url))?;
    for key in PINS.0 {
        let line = format!(
            "{{\"storageId\":{{\"securityOrigin\":\"{origin}\",\"isLocalStorage\":true}},\
             \"key\":\"{key}\",\"value\":\"{}\"}}",
            PINS.1
        );
        tab.call("DOMStorage.setDOMStorageItem", &line)?;
    }
    tab.load(None)?;
    println!("a guest's tab at {origin}, joined to the public loom; signing in");
    let (began, mut seen, mut open) = (Instant::now(), 0, false);
    let mut made = false;
    while began.elapsed() < Duration::from_secs(seconds) {
        // Enter signs a guest in; once a link is made the pool runs, and no key is pressed.
        if !made {
            tab.enter()?;
        }
        std::thread::sleep(Duration::from_secs(5));
        let marks: Vec<String> = tab.marks()?.iter().filter_map(|m| link(m)).collect();
        for mark in marks.iter().skip(seen) {
            println!("{:>4} s  {mark}", began.elapsed().as_secs());
            open |= mark.ends_with("bytes cross");
        }
        (seen, made) = (marks.len(), !marks.is_empty());
        if !made && began.elapsed() > Duration::from_secs(60) {
            return Err("the tab made no link in a minute: no sign-in, or no pool".into());
        }
    }
    println!("{}", if open { "A link opened." } else { "No link opened." });
    Ok(if open { 0 } else { 2 })
}

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = |i: usize| args.get(i).map(String::as_str);
    // (A URL goes into a line of JSON as it is.)
    let plain = |url: &str| !url.contains(['"', '\\']) && url.starts_with("http");
    let done = match (word(0), word(1), word(2).and_then(|s| s.parse().ok())) {
        (Some("boot"), Some(url), _) if plain(url) => boot(url),
        (Some("stranger"), Some(url), Some(seconds)) if plain(url) => stranger(url, seconds),
        _ => Err("usage: tab boot URL | tab stranger URL SECONDS".into()),
    };
    match done {
        Ok(status) => status.into(),
        Err(why) => {
            eprintln!("tab: {why}");
            1.into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::link;

    #[test]
    fn a_links_marks_read_as_what_happened_and_others_as_nothing() {
        let said = |mark: &str| link(mark).unwrap_or_default();
        assert_eq!(said("link:3:0"), "link 3: made, offering");
        assert_eq!(said("link:3:1"), "link 3: made, answering");
        assert_eq!(
            said("candidate:1:115"),
            "link 1: found its address as a STUN server sees it (srflx)"
        );
        assert_eq!(said("candidate:1:104"), "link 1: found a host address");
        assert_eq!(said("ice:2:101"), "link 2: checking");
        assert_eq!(said("ice:2:105"), "link 2: failed");
        assert_eq!(said("linked:2"), "link 2: OPEN: bytes cross");
        assert_eq!(said("unlinked:2"), "link 2: gone");
        assert!(
            ["first-frame", "frame", "grain", "settle", "", "ice"]
                .iter()
                .all(|m| link(m).is_none())
        );
    }
}

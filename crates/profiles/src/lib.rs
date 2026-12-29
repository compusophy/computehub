//! Profiles: each its own home in this browser, one in memory per page. A profile keeps its
//! files, theme, dock, home order, grain, AI model, report consent and outbox under its own
//! `localStorage` keys ([`key`], [`PER_PROFILE`]): profile 0's are the keys from before
//! profiles (`compusophy.<k>`), so nothing was ever moved, and profile n's are
//! `compusophy.<n>.<k>`. The device keeps the list ([`LIST`]), the profile that signed in last
//! ([`LAST`]) and whether a welcome said hello (`logon::SEEN`).
//!
//! The list, `CSPR 1 <next id>`, then a line a profile: its id, its face (8 hex: how many dots
//! its ring holds, `ui::icon::face`), `-` (or its PIN's record, [`Pin`]) and its name, the rest
//! of the line. Absent, it is the implied `0 00000000 - guest`, written only at the first
//! change. A new profile takes the fewest dots no other has (guest none, the first one, the
//! next two); Settings changes the signed-in one's ([`set_face`]). A face past the faces there
//! are is from before faces were dots: the profile shows its id's, as many as there can be.
//! Ids are never reused; a new profile also skips any id whose keys are still there, so no
//! profile inherits another's files. Failures are coded: a damaged list is set aside (only
//! profile 0 is offered), a newer one is read-only.

#![forbid(unsafe_code)]

use std::cell::Cell;

use ui::icon::FACES;

#[cfg(test)]
mod tests;

/// The device's keys: the list, a damaged one set aside, the profile that signed in last.
pub const LIST: &str = "compusophy.profiles";
pub const LIST_BAD: &str = "compusophy.profiles.bad";
pub const LAST: &str = "compusophy.last";
/// What a profile keeps, each under [`key`].
pub const PER_PROFILE: [&str; 13] = [
    "home",
    "home.bad",
    "home.mark",
    // (Says a profile's files are in the page's store of bytes, too large for `home`.)
    "home.big",
    "theme",
    "dock",
    "home.order",
    "grain",
    "ai.model",
    "reports",
    "outbox",
    // What the pool keeps: the devices linked, what the loom is given and whether it is let
    // loose, the cards and the public tape. Gone with the profile: a new one that came by
    // its number would else be linked, and let loose, as the old one was.
    "mesh.pins",
    "mesh.tape",
];
/// The most profiles a browser holds, and a name's longest (chars).
pub const MAX: usize = 8;
pub const NAME_MAX: usize = 24;

/// The refusals, as said.
pub const NO_NAME: &str = "Give it a name.";
pub const TAKEN: &str = "That name is taken.";
pub const FULL: &str = "This browser holds eight profiles at most.";
pub const LAST_ONE: &str = "A browser keeps at least one profile.";
pub const NEWER: &str = "made by a newer compusophyOS";
pub const GONE: &str = "That profile is gone.";
/// A damaged list, as reported.
pub const DAMAGED: &str = "Profiles did not read back (damaged); set aside";

thread_local! {
    /// The profile signed in to, once one is: the one whose keys [`own`] names; its face as the
    /// list last had it.
    static ACTIVE: Cell<Option<u32>> = const { Cell::new(None) };
    static FACE: Cell<u8> = const { Cell::new(0) };
}

/// Profile `id` is signed in to: its keys are [`own`]'s from now on, its face [`face`]'s as the
/// stored list (`stored`) has it.
pub fn sign(id: u32, stored: Option<&str>) {
    ACTIVE.with(|a| a.set(Some(id)));
    tell(&Profiles::read(stored).0, id);
}

/// Profile `id`'s face, as `list` has it, is [`face`]'s.
fn tell(list: &Profiles, id: u32) {
    FACE.with(|f| f.set(list.get(id).map_or(0, |p| p.face)));
}

/// The signed-in profile's face (0 before a sign-in).
pub fn face() -> u8 {
    FACE.with(Cell::get)
}

/// The stored list (`stored`) with the signed-in profile's face `face` (a count of dots, fewer
/// than [`FACES`]), and [`face()`] says so; none before a sign-in, nor for a damaged or newer
/// list.
pub fn set_face(stored: Option<&str>, face: &str) -> Option<String> {
    let (mut list, why) = Profiles::read(stored);
    let face = match face.as_bytes() {
        [d @ b'0'..=b'9'] if why.is_none() && d - b'0' < FACES => d - b'0',
        _ => return None,
    };
    let id = active()?;
    list.apply(Op::Face(id, face), &|_| false).ok()?;
    tell(&list, id);
    Some(list.format())
}

/// The profile signed in to, if any.
pub fn active() -> Option<u32> {
    ACTIVE.with(Cell::get)
}

/// The `localStorage` key of profile `id`'s `k` (`theme`, `home`, ...).
pub fn key(id: u32, k: &str) -> String {
    let mut out = String::from("compusophy.");
    if id > 0 {
        ui::push_num(&mut out, id as usize);
        out.push('.');
    }
    out + k
}

/// The signed-in profile's `k` (or profile 0's before a sign-in); `k` may be a first profile's
/// whole key (`compusophy.theme`).
pub fn own(k: &str) -> String {
    key(active().unwrap_or(0), k.strip_prefix("compusophy.").unwrap_or(k))
}

/// One profile: its id, its face (how many dots), its PIN's record ([`Pin`]) if it has one, its
/// name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub id: u32,
    pub face: u8,
    pub pin: Option<String>,
    pub name: String,
}

/// The list: the next id to give, and the profiles (one at least, [`MAX`] at most).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profiles {
    pub next: u32,
    pub list: Vec<Profile>,
}

/// A change to the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    Add { name: String, pin: Option<String> },
    Rename(u32, String),
    Face(u32, u8),
    SetPin(u32, Option<String>),
    Remove(u32),
}

impl Profiles {
    /// The one profile there is before any change: `guest`.
    pub fn implied() -> Profiles {
        let guest = Profile { id: 0, face: 0, pin: None, name: "guest".into() };
        Profiles { next: 1, list: vec![guest] }
    }

    /// The list as stored (absent: [`Profiles::implied`]), and why it could not be read as is:
    /// [`DAMAGED`] (then the implied list stands in) or [`NEWER`] (read-only).
    pub fn read(stored: Option<&str>) -> (Profiles, Option<&'static str>) {
        let Some(s) = stored else { return (Profiles::implied(), None) };
        let mut lines = s.split('\n');
        let head: Vec<&str> = lines.next().unwrap_or_default().split(' ').collect();
        let (version, next) = match head[..] {
            ["CSPR", v, n] => (v.parse::<u32>().ok(), n.parse::<u32>().ok()),
            _ => (None, None),
        };
        let newer = version.is_some_and(|v| v > 1);
        let list = next.filter(|_| version == Some(1) || newer).and_then(|next| {
            let mut list: Vec<Profile> = Vec::new();
            for l in lines {
                let p = line(l).filter(|p| p.id < next && list.len() < MAX)?;
                let dup = |q: &Profile| q.id == p.id || q.name.eq_ignore_ascii_case(&p.name);
                if list.iter().any(dup) {
                    return None;
                }
                list.push(p);
            }
            (!list.is_empty()).then_some(Profiles { next, list })
        });
        match (list, newer) {
            (Some(list), false) => (list, None),
            (Some(list), true) => (list, Some(NEWER)),
            (None, true) => (Profiles::implied(), Some(NEWER)),
            (None, false) => (Profiles::implied(), Some(DAMAGED)),
        }
    }

    /// The list as stored.
    pub fn format(&self) -> String {
        let mut out = String::from("CSPR 1 ");
        ui::push_num(&mut out, self.next as usize);
        for p in &self.list {
            out.push('\n');
            ui::push_num(&mut out, p.id as usize);
            out.push(' ');
            (0..8).rev().for_each(|i| out.push(hex(u32::from(p.face) >> (4 * i))));
            out = out + " " + p.pin.as_deref().unwrap_or("-") + " " + &p.name;
        }
        out
    }

    /// Profile `id`.
    pub fn get(&self, id: u32) -> Option<&Profile> {
        self.list.iter().find(|p| p.id == id)
    }

    /// Makes the change `op` (a new profile's id is the first from `next` whose keys are not
    /// `taken`); the id it touched, or why not.
    pub fn apply(&mut self, op: Op, taken: &dyn Fn(u32) -> bool) -> Result<u32, &'static str> {
        let unique = |list: &[Profile], name: &str, id: Option<u32>| {
            let clash = |p: &Profile| Some(p.id) != id && p.name.eq_ignore_ascii_case(name);
            if list.iter().any(clash) { Err(TAKEN) } else { Ok(()) }
        };
        match op {
            Op::Add { name, pin } => {
                if self.list.len() >= MAX {
                    return Err(FULL);
                }
                unique(&self.list, &name, None)?;
                let id = (self.next..self.next.saturating_add(64)).find(|&id| !taken(id));
                let id = id.filter(|&id| id < u32::MAX).ok_or(FULL)?;
                let face = (0..FACES).find(|&f| self.list.iter().all(|p| p.face != f));
                self.next = id + 1;
                self.list.push(Profile { id, face: face.unwrap_or(0), pin, name });
                Ok(id)
            }
            Op::Face(id, face) => {
                self.list.iter_mut().find(|p| p.id == id).ok_or(GONE)?.face = face;
                Ok(id)
            }
            Op::Rename(id, name) => {
                unique(&self.list, &name, Some(id))?;
                self.list.iter_mut().find(|p| p.id == id).ok_or(GONE)?.name = name;
                Ok(id)
            }
            Op::SetPin(id, pin) => {
                self.list.iter_mut().find(|p| p.id == id).ok_or(GONE)?.pin = pin;
                Ok(id)
            }
            Op::Remove(id) => {
                self.get(id).ok_or(GONE)?;
                if self.list.len() <= 1 {
                    return Err(LAST_ONE);
                }
                self.list.retain(|p| p.id != id);
                Ok(id)
            }
        }
    }
}

/// A list line: `<id> <face hex> <pin or -> <name>` (a face from before faces were dots shows
/// its id's dots, as many as there can be).
fn line(l: &str) -> Option<Profile> {
    let mut f = l.splitn(4, ' ');
    let id: u32 = f.next()?.parse().ok()?;
    let face = f.next().filter(|s| s.len() == 8).and_then(|s| u32::from_str_radix(s, 16).ok())?;
    let most = u32::from(FACES) - 1;
    let face = (if face <= most { face } else { id.min(most) }) as u8;
    let pin = Some(f.next()?).filter(|p| *p != "-");
    if pin.is_some_and(|p| Pin::read(p).is_none()) {
        return None;
    }
    let name = f.next()?;
    let pin = pin.map(str::to_string);
    (clean(name).ok()? == name).then(|| Profile { id, face, pin, name: name.into() })
}

/// A PIN as the list keeps it, never the PIN itself: `p1:<digits>:<iterations>:<salt>:<hash>`,
/// PBKDF2-HMAC-SHA-256 of the digits with a 16-byte random salt (hex), the 32 bytes it gave
/// (hex). The number of digits is kept, so typing the last one checks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pin {
    pub len: usize,
    pub iterations: u32,
    pub salt: [u8; 16],
    pub hash: [u8; 32],
}

/// The iterations a new PIN is hashed with: days of a CPU for every 8-digit PIN.
pub const ITERATIONS: u32 = 100_000;

impl Pin {
    /// A PIN's record, if well formed (4 to 8 digits).
    pub fn read(s: &str) -> Option<Pin> {
        let f: Vec<&str> = s.split(':').collect();
        let ["p1", len, iterations, salt, hash] = f[..] else { return None };
        let len = len.parse().ok().filter(|n| (4..=8).contains(n))?;
        let iterations = iterations.parse().ok().filter(|&n| n > 0)?;
        Some(Pin { len, iterations, salt: unhex(salt)?, hash: unhex(hash)? })
    }

    /// The record the list keeps.
    pub fn format(&self) -> String {
        let mut out = String::from("p1:");
        ui::push_num(&mut out, self.len);
        out.push(':');
        ui::push_num(&mut out, self.iterations as usize);
        for bytes in [&self.salt[..], &self.hash[..]] {
            out.push(':');
            bytes.iter().for_each(|b| out.extend([hex(u32::from(*b) >> 4), hex(u32::from(*b))]));
        }
        out
    }
}

/// `N` bytes from `2N` lowercase hex digits.
fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    let digit = |c: u8| b"0123456789abcdef".iter().position(|&d| d == c);
    let mut out = [0; N];
    (s.len() == 2 * N).then_some(())?;
    for (o, p) in out.iter_mut().zip(s.as_bytes().chunks(2)) {
        *o = (digit(p[0])? * 16 + digit(p[1])?) as u8;
    }
    Some(out)
}

/// A name as kept: control chars dropped, trimmed, at most [`NAME_MAX`] chars; or why not.
pub fn clean(name: &str) -> Result<String, &'static str> {
    let kept: String = name.chars().filter(|c| !c.is_control()).collect();
    let cut: String = kept.trim().chars().take(NAME_MAX).collect();
    let cut = cut.trim_end();
    if cut.is_empty() { Err(NO_NAME) } else { Ok(cut.into()) }
}

/// The hex digit of `n`'s low four bits.
fn hex(n: u32) -> char {
    char::from(b"0123456789abcdef"[n as usize & 15])
}

/// Whether the stored list (`stored`) still holds the signed-in profile: a profile removed in
/// another tab keeps nothing more here.
pub fn listed(stored: Option<&str>) -> bool {
    let id = active().unwrap_or(0);
    Profiles::read(stored).0.get(id).is_some()
}

/// Whether a panic stays unreported: the signed-in profile turned reports off, or, before
/// anyone signed in, any listed profile did (`get` reads `localStorage`).
pub fn quiet(get: &dyn Fn(&str) -> Option<String>) -> bool {
    let off = |id: u32| get(&key(id, "reports")).as_deref() == Some("off");
    match active() {
        Some(id) => off(id),
        None => Profiles::read(get(LIST).as_deref()).0.list.iter().any(|p| off(p.id)),
    }
}

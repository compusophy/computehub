//! A store of bytes under names ([`crate::Ctl::blob_put`], [`crate::Ctl::blob_get`],
//! [`crate::Ctl::blob_remove`]), in IndexedDB: for what `localStorage` will not hold, a person's
//! files past its few megabytes. Bytes go in as they are, where `localStorage` keeps a string
//! (two bytes a char). A put and a get each answer with one event, later
//! ([`Event::Stored`], [`Event::Loaded`]); a removal answers nothing, nor does erasing all of it
//! ([`crate::Ctl::blob_erase`]). It has a database of its
//! own, named for the mount (never the mesh's, whose version no tab could move while another
//! held it open), opened at the first ask; asks made before it opens wait for it. Where the
//! browser has no IndexedDB, or it fails, a put answers that it did not take and a get that
//! nothing is there. Plain `Reflect` calls, as the links' are: less glue in the boot download.

use std::rc::Rc;

use js_sys::Uint8Array;
use wasm_bindgen::JsValue;

use crate::io::later;
use crate::link::{call, get, global, on};
use crate::{Event, Shared, bytes, dispatch};

const DB: &str = "compusophy-files";
const STORE: &str = "files";

/// What is asked of the store.
pub(crate) enum Ask {
    Put(String, Vec<u8>),
    Get(String),
    Remove(String),
    Erase,
}

/// The database once open (undefined before, null where there is none), whether it is being
/// opened, and the asks that wait for it.
#[derive(Default)]
pub(crate) struct Blobs {
    db: JsValue,
    opening: bool,
    waiting: Vec<Ask>,
}

/// Does `ask`, now or once the database is open.
pub(crate) fn ask(s: &Rc<Shared>, ask: Ask) {
    let mut b = s.blobs.borrow_mut();
    if !b.db.is_undefined() {
        drop(b);
        return run(s, ask);
    }
    b.waiting.push(ask);
    if std::mem::replace(&mut b.opening, true) {
        return;
    }
    drop(b);
    let name = crate::mount::keyed(DB);
    let req = call(&global("indexedDB"), "open", &[&name.as_str().into(), &1.into()]);
    if req.is_undefined() {
        return opened(s, JsValue::NULL);
    }
    on(s, &req, "onupgradeneeded", 0, |_, _, e| {
        _ = call(&get(&get(e, "target"), "result"), "createObjectStore", &[&STORE.into()]);
    });
    on(s, &req, "onerror", 0, |s, _, _| opened(s, JsValue::NULL));
    on(s, &req, "onsuccess", 0, |s, _, e| opened(s, get(&get(e, "target"), "result")));
}

/// The database is `db` (null: there is none): what waited is done.
fn opened(s: &Rc<Shared>, db: JsValue) {
    let waiting = {
        let mut b = s.blobs.borrow_mut();
        b.db = db;
        std::mem::take(&mut b.waiting)
    };
    waiting.into_iter().for_each(|ask| run(s, ask));
}

/// Does `ask` in a transaction of its own. A put has taken when its transaction completes,
/// and not when it aborts (a full disk aborts it, after any error of its request).
fn run(s: &Rc<Shared>, ask: Ask) {
    let db = s.blobs.borrow().db.clone();
    let mode = if matches!(ask, Ask::Get(_)) { "readonly" } else { "readwrite" };
    let tx = call(&db, "transaction", &[&STORE.into(), &mode.into()]);
    let store = call(&tx, "objectStore", &[&STORE.into()]);
    match ask {
        Ask::Put(..) if store.is_undefined() => later(s, Event::Stored { ok: false }),
        Ask::Get(_) if store.is_undefined() => later(s, Event::Loaded { data: None }),
        Ask::Remove(_) | Ask::Erase if store.is_undefined() => {}
        Ask::Put(key, data) => {
            on(s, &tx, "oncomplete", 0, |s, _, _| _ = dispatch(s, Event::Stored { ok: true }));
            on(s, &tx, "onabort", 0, |s, _, _| _ = dispatch(s, Event::Stored { ok: false }));
            _ = call(&store, "put", &[&Uint8Array::from(&data[..]).into(), &key.as_str().into()]);
        }
        Ask::Get(key) => {
            let req = call(&store, "get", &[&key.as_str().into()]);
            if req.is_undefined() {
                return later(s, Event::Loaded { data: None });
            }
            on(s, &req, "onerror", 0, |s, _, _| _ = dispatch(s, Event::Loaded { data: None }));
            on(s, &req, "onsuccess", 0, |s, _, e| {
                let got = get(&get(e, "target"), "result");
                // (What was put is bytes: anything else there is no one's.)
                let data = (get(&got, "byteLength").as_f64().is_some())
                    .then(|| bytes(&Uint8Array::new(&got)));
                dispatch(s, Event::Loaded { data });
            });
        }
        Ask::Remove(key) => _ = call(&store, "delete", &[&key.as_str().into()]),
        Ask::Erase => _ = call(&store, "clear", &[]),
    }
}

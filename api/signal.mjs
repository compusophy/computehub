// POST /api/signal: pairing for the mesh. Two tabs swap WebRTC descriptions here once, by a
// short code, then talk tab to tab; nothing else passes through. The body is lines of text:
//
//   host\n<offer>          keeps the offer under a new code; answers the code (429: the address
//                          has enough codes kept here, PER_WHO_KEPT; 503: the table is full)
//   meet\n<box>\n<offer>   keeps the offer under a mailbox two linked devices name (24 hex
//                          digits from a secret only they hold), replacing the last; the rest
//                          below works with a mailbox as with a code (429 and 503 as host, but
//                          an address may always replace what it keeps in a mailbox itself)
//   join\n<code>           answers the offer kept under the code (404: none, or not here yet;
//                          410: answered, and the answer not yet read; 409: answered, and the
//                          answer read, which only the instance that gave it out can say)
//   answer\n<code>\n<sdp>  keeps the answer to the code's offer
//   poll\n<code>           answers the answer, once (204: none yet; 404: no such code)
//   wait\n<offer>          as host, and the code is also given to whoever seeks next: the
//                          public place, where two tabs that do not know each other meet
//                          (each chose to: the loom's "join the public loom"). An address has
//                          PER_WHO offers waiting there at most (429 past that; else as host)
//   seek\n<code>\n<code>..  answers a code that waits and is not the asker's own, nor one of
//                          those it read and left (the lines after its own, SKIPS at most):
//                          each address's in turn, and of an address's the one given out least
//                          lately (204: no such waits), so that one who leaves many offers has
//                          one turn in a round, as one who leaves one. It waits on until it is
//                          answered: one who reads an offer and leaves it takes it from no one.
//                          An offer that waits says one key (400 else)
//
// Codes live in this instance's own memory for TTL_MS, then are forgotten, as is an answer once
// read: nothing is stored anywhere else. Another instance knows none of them, so a tab that misses
// (404) tries again, which mostly reaches this one. Guards, all best effort: this site's own pages
// or a friend's (FRIENDS: pages the OS is mounted in), requests per address a minute, a cap on
// codes kept and on a body's size; of the codes kept an address has made so many at most
// (PER_WHO_KEPT: by host, meet or wait, and whether one waits, was answered or was read), so that
// no few addresses fill the table for all; and in the public place an address has so many offers
// and its turn. An address is `whose` in each of these: an IPv6 one is its first 64 bits (a home
// or a host has all the rest, and would else have a fresh allowance with each it takes). A
// description holds the tab's addresses, which is why it lives briefly.

// (The pool lets an offer of its own stand longer than this, `OFFER` in its hub's public.rs: so
// a code that still waits here is one whose tab still holds the offer, or has gone.)
const TTL_MS = 180e3;
const MAX_BODY = 32 << 10;
const MAX_CODES = 2000;
const PER_MINUTE = 120;
// Code letters: no 0/O, 1/I/L, 2/Z, 5/S, 8/B.
const ALPHABET = '34679ACDEFGHJKMNPQRTUVWXY';
const CODE_LEN = 5;
const MAILBOX = /^[0-9A-F]{24}$/;
const MAX_WAITING = 500;
const PER_WHO = 8;
// The codes of one address's making kept at once, at most, whatever came of them. Its people need
// few: a code shown to pair a device; a mailbox for each device linked for good that is away
// (replaced in place, so one however long it is away); an offer in the public place for each tab
// that joined it; and each a code's time more once answered, and again once read. Five devices in
// one home, each linked to each and all starting at once, stay under it (ten mailboxes, and a
// code and an offer or two for each). Past it a mailbox's offer or a public one is refused and
// its tab tries again; a code to pair is refused, and given again once one of the address's is
// forgotten. So the table takes MAX_CODES / PER_WHO_KEPT addresses to fill (63: IPv4 addresses,
// or IPv6 /64s), where six filled it, each at the requests a minute an address is let.
const PER_WHO_KEPT = 32;
const SKIPS = 16;
const MAX_KEY = 256;
const codes = new Map();
const hits = new Map();
// The codes that wait in the public place, oldest first.
let waiting = [];
// Each address that has left an offer there: when its offers last had their turn (`n`, a count of
// turns: at first, after those who waited before it), kept for as long as it goes on leaving them
// (`t`, its last offer or turn).
const turns = new Map();
let turn = 0;

// Whether `key` may make one more request this minute (counting it if so).
function allow(key, now) {
  if (hits.size > 10000) {
    for (const [k, ts] of hits) if (now - ts[ts.length - 1] > 60e3) hits.delete(k);
  }
  const recent = (hits.get(key) || []).filter((t) => now - t < 60e3);
  hits.set(key, recent);
  if (recent.length >= PER_MINUTE) return false;
  recent.push(now);
  return true;
}

function forget(now) {
  for (const [c, e] of codes) if (now - e.t > TTL_MS) codes.delete(c);
  // (Twice a code's time: a tab leaves its next offer a little after this forgets the last.)
  for (const [w, e] of turns) if (now - e.t > 2 * TTL_MS) turns.delete(w);
}

// How many of the codes kept `who` made: those that wait, those answered and those read.
function kept(who) {
  let n = 0;
  for (const e of codes.values()) if (e.who === who) n += 1;
  return n;
}

// Whose a request is, and so a code or an offer in the public place, as far as its address says:
// an IPv4 address (alone, or at the end of an IPv6 one that maps it), or an IPv6 address's first
// 64 bits, written one way.
function whose(address) {
  const v4 = address.match(/(\d+\.\d+\.\d+\.\d+)$/);
  if (v4) return v4[1];
  if (!address.includes(':')) return address;
  const [head, tail] = address.split('::');
  const [h, t] = [head ? head.split(':') : [], tail ? tail.split(':') : []];
  const gap = tail === undefined ? [] : Array(Math.max(0, 8 - h.length - t.length)).fill('0');
  const groups = [...h, ...gap, ...t].slice(0, 4);
  return groups.map((g) => g.toLowerCase().replace(/^0+(?=.)/, '')).join(':');
}

function newCode() {
  for (let i = 0; i < 20; i++) {
    let c = '';
    const bytes = crypto.getRandomValues(new Uint8Array(CODE_LEN));
    for (const b of bytes) c += ALPHABET[b % ALPHABET.length];
    if (!codes.has(c)) return c;
  }
  return null;
}

function send(res, status, text = '') {
  res.statusCode = status;
  res.setHeader('content-type', 'text/plain; charset=utf-8');
  res.setHeader('cache-control', 'no-store');
  res.end(text);
}

async function readBody(req, max) {
  const parts = [];
  let n = 0;
  for await (const part of req) {
    n += part.length;
    if (n > max) return null;
    parts.push(part);
  }
  return Buffer.concat(parts).toString('utf8');
}

// Whether `sdp` looks like a session description, and nothing else.
function description(sdp) {
  return typeof sdp === 'string' && sdp.startsWith('v=0') && sdp.length <= MAX_BODY;
}

// Whether a description says one key, in plain letters and no long one: all the pool answers in
// the public place (a browser holds the far end to the key said with the stream, which may come
// after another). Plain, so that this and the pool, which counts bytes, read every key alike.
function oneKey(sdp) {
  const said = sdp.split('\n').filter((l) => l.startsWith('a=fingerprint:'));
  const ends = /^[ \t\r]+|[ \t\r]+$/g;
  const keys = new Set(said.map((l) => l.slice('a=fingerprint:'.length).replace(ends, '')));
  const [key] = keys;
  return keys.size === 1 && key.length <= MAX_KEY && /^[\x20-\x7e]+$/.test(key);
}

// The pages the OS is mounted in as a cartridge (os::cartridge: secretspace's Battlestation),
// whose OS calls this function from their own origin: compusophy's own sites, nothing else.
// Each api/*.mjs ships alone, so each holds this list and the two functions below.
const FRIENDS = [
  'https://compusophy.com',
  'https://secretspace.compusophy.com',
  'https://secretspace-seven.vercel.app',
];

// Whether the caller may: this site's own page (Origin, and Sec-Fetch-Site when a browser sends
// it), or a friend's, whose browser is then told it may read the answer (CORS).
function caller(req, res) {
  const host = req.headers['x-forwarded-host'] || req.headers.host;
  const origin = req.headers.origin;
  const site = req.headers['sec-fetch-site'];
  if (origin === `https://${host}`) return site === undefined || site === 'same-origin';
  if (!FRIENDS.includes(origin)) return false;
  res.setHeader('access-control-allow-origin', origin);
  res.setHeader('vary', 'origin');
  return true;
}

// A friend's browser asks first (a preflight) before a POST it would not send unasked.
function preflight(req, res) {
  const ok = caller(req, res);
  if (ok) {
    res.setHeader('access-control-allow-methods', 'POST');
    res.setHeader('access-control-allow-headers', 'content-type');
    res.setHeader('access-control-max-age', '86400');
  }
  res.statusCode = ok ? 204 : 403;
  res.end();
}

export default async function handler(req, res) {
  if (req.method === 'OPTIONS') return preflight(req, res);
  if (req.method !== 'POST') return send(res, 405, 'POST only');
  if (!caller(req, res)) return send(res, 403, 'this site and its friends only');
  const now = Date.now();
  const from = String(req.headers['x-forwarded-for'] || '').split(',')[0].trim() || 'unknown';
  const who = whose(from);
  if (!allow(who, now)) return send(res, 429, 'rate limited');
  const text = await readBody(req, MAX_BODY);
  if (text === null) return send(res, 413, 'too long');
  forget(now);
  const nl = text.indexOf('\n');
  const op = nl < 0 ? text : text.slice(0, nl);
  const rest = nl < 0 ? '' : text.slice(nl + 1);
  const [code, ...more] = rest.split('\n');
  const entry = codes.get(code.trim().toUpperCase());
  switch (op) {
    case 'host':
    case 'wait': {
      if (!description(rest)) return send(res, 400, 'not a description');
      if (op === 'wait' && !oneKey(rest)) return send(res, 400, 'not one key');
      // (The public place is every address's: one has so many offers waiting there, no more.)
      const mine = (w) => codes.get(w)?.who === who && !codes.get(w).answer;
      if (op === 'wait' && waiting.filter(mine).length >= PER_WHO) {
        return send(res, 429, 'enough waiting');
      }
      // (And the table is every address's: one has so many codes kept in it, whatever came of
      // them, so one that answers its own offers as it leaves them holds no more than another.)
      if (kept(who) >= PER_WHO_KEPT) return send(res, 429, 'enough codes');
      if (codes.size >= MAX_CODES) return send(res, 503, 'busy');
      const c = newCode();
      if (!c) return send(res, 503, 'busy');
      codes.set(c, { t: now, offer: rest, answer: null, who });
      if (op === 'wait') {
        waiting = [...waiting, c].slice(-MAX_WAITING);
        turns.set(who, { n: turns.get(who)?.n ?? ++turn, t: now });
      }
      return send(res, 200, c);
    }
    case 'seek': {
      // A code that still waits unanswered and is not the asker's own nor one it read and left:
      // of the address whose offers had their turn least lately, the one given out least lately.
      // It goes to the back, and waits on for whoever asks next.
      const skip = new Set([code, ...more].slice(0, SKIPS + 1).map((c) => c.trim().toUpperCase()));
      waiting = waiting.filter((c) => codes.has(c) && !codes.get(c).answer);
      const at = (c) => turns.get(codes.get(c).who)?.n ?? 0;
      let found;
      for (const c of waiting) {
        if (!skip.has(c) && (found === undefined || at(c) < at(found))) found = c;
      }
      if (!found) return send(res, 204);
      turns.set(codes.get(found).who, { n: ++turn, t: now });
      waiting = [...waiting.filter((c) => c !== found), found];
      return send(res, 200, found);
    }
    case 'meet': {
      const box = code.trim().toUpperCase();
      const sdp = more.join('\n');
      if (!MAILBOX.test(box)) return send(res, 400, 'not a mailbox');
      if (!description(sdp)) return send(res, 400, 'not a description');
      // (A mailbox the address keeps already is replaced, and counts once: a device goes on
      // offering to one that is away however many codes its address has. Any other is one more.)
      if (codes.get(box)?.who !== who && kept(who) >= PER_WHO_KEPT) {
        return send(res, 429, 'enough codes');
      }
      if (!codes.has(box) && codes.size >= MAX_CODES) return send(res, 503, 'busy');
      codes.set(box, { t: now, offer: sdp, answer: null, who });
      return send(res, 200);
    }
    case 'join':
      if (!entry) return send(res, 404, 'no such code');
      // (Whoever answered learns by these whether anyone tried: read, or still unread.)
      if (entry.read) return send(res, 409, 'read');
      return entry.answer ? send(res, 410, 'answered') : send(res, 200, entry.offer);
    case 'answer': {
      const sdp = more.join('\n');
      if (!entry || entry.answer) return send(res, 404, 'no such code');
      if (!description(sdp)) return send(res, 400, 'not a description');
      // (Kept its time again from now: an answer taken is not forgotten before it is read.)
      [entry.answer, entry.t] = [sdp, now];
      return send(res, 200);
    }
    case 'poll': {
      if (!entry || entry.read) return send(res, 404, 'no such code');
      if (!entry.answer) return send(res, 204);
      // Given once. That it was read is kept the code's time over, and nothing else of it but
      // whose it was (it is one of the codes that address has kept, still).
      const read = { t: now, offer: '', answer: '-', read: true, who: entry.who };
      codes.set(code.trim().toUpperCase(), read);
      return send(res, 200, entry.answer);
    }
    default:
      return send(res, 400, 'host, meet, join, answer, poll, wait or seek');
  }
}

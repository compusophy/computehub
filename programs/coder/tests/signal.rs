//! The meeting place (`api/signal.mjs`, where two tabs swap WebRTC descriptions by a code), run
//! under Node as Vercel runs it: the exchange a pairing makes, and its guards by address, which
//! keep a few addresses from filling the table of codes for everyone.

#![forbid(unsafe_code)]

use std::process::Command;

/// What every scene starts with: the real handler, the clock (`t`, in ms, which a scene moves),
/// `post`, one POST of `body` from the address `from` (its status and text), and `show`, which
/// prints those.
const STAGE: &str = r#"
import { pathToFileURL } from 'node:url';
const { default: handler } = await import(pathToFileURL(process.argv[1]).href);
let t = Date.now();
Date.now = () => t;
const post = async (from, body) => {
  const headers = { origin: 'https://h.test', host: 'h.test', 'x-forwarded-for': from };
  const parts = async function* () { yield Buffer.from(body); };
  const req = { method: 'POST', headers, [Symbol.asyncIterator]: parts };
  const res = { statusCode: 0, text: '', setHeader() {}, end(text = '') { res.text = text; } };
  await handler(req, res);
  return [res.statusCode, res.text];
};
const show = async (from, body) => console.log((await post(from, body)).join(' ').trim());
const key = '\na=fingerprint:sha-256 AA:AA';
"#;

/// A limit the function holds itself to: the number of its `const NAME = n;`.
fn limit(name: &str) -> u64 {
    let head = ["const ", name, " = "].concat();
    let said = include_str!("../../../api/signal.mjs").lines().find_map(|l| l.strip_prefix(&*head));
    let n: Option<f64> = said.and_then(|s| s.strip_suffix(';')).and_then(|s| s.parse().ok());
    n.unwrap_or_else(|| panic!("api/signal.mjs says no {name}")) as u64
}

/// What `scene` printed, run after [`STAGE`] with the limits named in `limits` as its arguments.
fn play(scene: &str, limits: &[&str]) -> String {
    let api = concat!(env!("CARGO_MANIFEST_DIR"), "/../../api/signal.mjs");
    let script = [STAGE, scene].concat();
    let limits = limits.iter().map(|l| limit(l).to_string());
    let mut node = Command::new("node");
    node.args(["--input-type=module", "-e", &script, api]).args(limits);
    let out = node.output().expect("node runs the meeting place, as Vercel does: install Node");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A code shown, joined, answered and read; a mailbox the same, and replaced; an offer left in
/// the public place and found; what is no request; and a code forgotten after its time.
const EXCHANGE: &str = r#"
const [a, b, box] = ['10.0.0.1', '10.0.0.2', 'AB'.repeat(12)];
const [status, code] = await post(a, 'host\nv=0 offer');
console.log(status, /^[34679ACDEFGHJKMNPQRTUVWXY]{5}$/.test(code));
await show(b, `join\n${code.toLowerCase()}`);
await show(a, `poll\n${code}`);
await show(b, `answer\n${code}\nv=0 answer`);
await show(b, `join\n${code}`);
await show(a, `poll\n${code}`);
await show(a, `poll\n${code}`);
await show(b, `join\n${code}`);
await show(a, `meet\n${box}\nv=0 first`);
await show(b, `join\n${box}`);
await show(b, `answer\n${box}\nv=0 answer`);
await show(a, `poll\n${box}`);
await show(a, `meet\n${box}\nv=0 second`);
await show(b, `join\n${box}`);
const [, waits] = await post(a, `wait\nv=0 public${key}`);
await show(a, `seek\n${waits}`);
console.log((await post(b, 'seek\n'))[1] === waits);
await show(a, 'wait\nv=0 no key');
await show(a, 'host\nhello');
await show(a, 'meet\nnowhere\nv=0 offer');
await show(a, 'dance');
t += 181e3;
await show(b, `join\n${box}`);
"#;

#[test]
fn a_code_is_shown_joined_answered_and_read_once() {
    let said = [
        "200 true",
        "200 v=0 offer",
        "204",
        "200",
        "410 answered",
        "200 v=0 answer",
        "404 no such code",
        "409 read",
        // The mailbox: kept, joined, answered, read; then a new offer in the place of all that.
        "200",
        "200 v=0 first",
        "200",
        "200 v=0 answer",
        "200",
        "200 v=0 second",
        // The public place: its own offer is not what a tab finds, another's is.
        "204",
        "true",
        "400 not one key",
        "400 not a description",
        "400 not a mailbox",
        "400 host, meet, join, answer, poll, wait or seek",
        "404 no such code",
    ];
    assert_eq!(play(EXCHANGE, &[]), said.join("\n"));
}

/// One address asks for codes a second apart until it is refused, then for a mailbox and a
/// public offer; another asks for each; the first's first code is answered, then read; a code's
/// time after its second code was made it asks twice more. Then a third leaves public offers
/// until refused, answers them, and goes on leaving offers, answering each itself as it does.
const CAP: &str = r#"
const [a, b, c] = ['10.0.0.1', '10.0.0.2', '10.0.0.3'];
const [codes, made] = [[], []];
let last = [200];
while (last[0] === 200 && codes.length < 99) {
  t += 1000;
  last = await post(a, 'host\nv=0 offer');
  if (last[0] !== 200) break;
  codes.push(last[1]);
  made.push(t);
}
console.log(codes.length, ...last);
const asks = ['host\nv=0 offer', `meet\n${'AB'.repeat(12)}\nv=0 offer`, `wait\nv=0 offer${key}`];
for (const body of asks.slice(1)) await show(a, body);
for (const body of asks) console.log((await post(b, body))[0]);
await show(b, `answer\n${codes[0]}\nv=0 answer`);
await show(a, asks[0]);
await show(a, `poll\n${codes[0]}`);
await show(a, asks[0]);
t = made[1] + 180e3 + 1;
console.log((await post(a, asks[0]))[0]);
await show(a, asks[0]);
const leave = async (answered) => {
  const left = [];
  for (;;) {
    const [status, text] = await post(c, asks[2]);
    if (status !== 200) return [left, `${left.length} ${status} ${text}`];
    left.push(text);
    if (answered) await post(c, `answer\n${text}\nv=0 answer`);
  }
};
const [left, said] = await leave(false);
console.log(said);
for (const code of left) await post(c, `answer\n${code}\nv=0 answer`);
console.log((await leave(true))[1]);
"#;

#[test]
fn an_address_keeps_so_many_codes_and_another_is_refused_none_for_it() {
    let (kept, waiting) = (limit("PER_WHO_KEPT"), limit("PER_WHO"));
    let said = [
        // So many, then no more of any kind; and what another address asks it is given.
        format!("{kept} 429 enough codes"),
        "429 enough codes".into(),
        "429 enough codes".into(),
        "200\n200\n200".into(),
        // Answered, and then read, a code is still one the address keeps.
        "200".into(),
        "429 enough codes".into(),
        "200 v=0 answer".into(),
        "429 enough codes".into(),
        // One forgotten, one more given, and no more.
        "200".into(),
        "429 enough codes".into(),
        // The public place as it was: so many wait unanswered. And one who answers its own
        // offers as it leaves them, which that never counted, keeps no more than anyone.
        format!("{waiting} 429 enough waiting"),
        format!("{} 429 enough codes", kept - waiting),
    ];
    assert_eq!(play(CAP, &[]), said.join("\n"));
}

/// As many addresses as could fill the table before each ask for codes as fast as an address
/// is let, a code's time long; then another asks for a code, a mailbox and a public offer. A
/// code's time later, addresses one after another each ask for codes until refused, until one
/// is told the table is full: how many it took, and how many codes that one got.
const FILL: &str = r#"
const [most, kept, rate, life] = process.argv.slice(2).map(Number);
const few = Math.ceil(most / (rate * life / 60e3));
const told = {};
for (let i = 0; i < rate * life / 60e3; i++) {
  for (let a = 1; a <= few; a++) {
    const [status, text] = await post(`10.0.0.${a}`, 'host\nv=0 offer');
    const what = status === 200 ? 'given' : text;
    told[what] = (told[what] || 0) + 1;
  }
  t += 60e3 / rate;
}
console.log(few, Object.entries(told).map(([what, n]) => `${what}: ${n}`).join(', '));
const asks = ['host\nv=0 offer', `meet\n${'AB'.repeat(12)}\nv=0 offer`, `wait\nv=0 offer${key}`];
for (const body of asks) console.log((await post('10.0.1.1', body))[0]);
t += life + 1;
let [n, got, last] = [0, 0, ''];
while (last !== '503 busy' && n < 999) {
  [n, got] = [n + 1, 0];
  for (;;) {
    const [status, text] = await post(`10.2.${n >> 8}.${n & 255}`, 'host\nv=0 offer');
    last = `${status} ${text}`;
    if (status !== 200) break;
    got += 1;
  }
}
console.log(n, got, last);
"#;

#[test]
fn the_few_addresses_that_filled_the_table_no_longer_do() {
    let limits = ["MAX_CODES", "PER_WHO_KEPT", "PER_MINUTE", "TTL_MS"];
    let [most, kept, rate, life] = limits.map(limit);
    // Six, at 120 requests a minute and three minutes a code: 2,160 codes asked for where the
    // table holds 2,000. Each is now given its 32 and refused the rest, and a seventh address
    // finds room for all it asks.
    let few = most.div_ceil(rate * life / 60_000);
    let (asked, given) = (few * rate * life / 60_000, few * kept);
    assert_eq!((few, asked > most, given < most), (6, true, true));
    // To fill it now takes as many addresses as the table's size over what one may keep, each
    // keeping all it may at once: 63, the last of them told so after its 16th code.
    let full = most.div_ceil(kept);
    let rest = most - (full - 1) * kept;
    assert_eq!((full, rest), (63, 16));
    let said = [
        format!("{few} given: {given}, enough codes: {}", asked - given),
        "200\n200\n200".into(),
        format!("{full} {rest} 503 busy"),
    ];
    assert_eq!(play(FILL, &limits), said.join("\n"));
}

/// One home's IPv6 /64, a new address of it at each request and written three ways, asks for
/// codes until refused, and another /64 asks for one; a minute on it asks for a code that is
/// not there until told anything else, and the other /64 asks once; a minute on an IPv4
/// address does, as itself and as the IPv6 address that maps it by turns.
const HOME: &str = r#"
const hex = (i) => i.toString(16);
const home = (i) => [
  `2001:db8:1:2::${hex(i)}`,
  `2001:0db8:0001:0002:0000:0000:${hex(i)}:1`,
  `2001:DB8:1:2:${hex(i).toUpperCase()}::`,
][i % 3];
const until = async (status, from, body) => {
  for (let n = 0; ; n++) {
    const last = await post(from(n), body);
    if (last[0] !== status || n > 999) return [n, ...last].join(' ');
  }
};
console.log(await until(200, (n) => home(n + 1), 'host\nv=0 offer'));
console.log((await post('2001:db8:1:3::1', 'host\nv=0 offer'))[0]);
t += 61e3;
console.log(await until(404, (n) => home(n + 5000), 'poll\nNONE'));
await show('2001:db8:1:3::1', 'poll\nNONE');
t += 61e3;
console.log(await until(404, (n) => ['10.0.0.9', '::ffff:10.0.0.9'][n % 2], 'poll\nNONE'));
"#;

#[test]
fn an_ipv6_home_has_one_allowance_whichever_of_its_addresses_asks() {
    let (kept, rate) = (limit("PER_WHO_KEPT"), limit("PER_MINUTE"));
    let said = [
        // Its codes are one address's, and its neighbour's are its own.
        format!("{kept} 429 enough codes"),
        "200".into(),
        // Its requests a minute too, where each new address had a minute's worth of its own.
        format!("{rate} 429 rate limited"),
        "404 no such code".into(),
        format!("{rate} 429 rate limited"),
    ];
    assert_eq!(play(HOME, &[]), said.join("\n"));
}

/// One address keeps offers in mailboxes until refused, and is refused one more; it replaces
/// its first, which another then joins; its second is answered and read, and it replaces that;
/// it is refused a new one still. Another address keeps an offer in its third mailbox: the
/// first then has room for a new one, and none to take the third back.
const BOX: &str = r#"
const [a, b] = ['10.0.0.1', '10.0.0.2'];
const box = (i) => `AB${i.toString(16).toUpperCase().padStart(22, '0')}`;
let n = 0;
while (n < 99 && (await post(a, `meet\n${box(n)}\nv=0 first`))[0] === 200) n += 1;
console.log(n);
await show(a, `meet\n${box(n)}\nv=0 first`);
await show(a, `meet\n${box(0)}\nv=0 second`);
await show(b, `join\n${box(0).toLowerCase()}`);
await show(b, `answer\n${box(1)}\nv=0 answer`);
await show(a, `poll\n${box(1)}`);
await show(a, `meet\n${box(1)}\nv=0 second`);
await show(b, `join\n${box(1)}`);
await show(a, `meet\n${box(n)}\nv=0 first`);
await show(b, `meet\n${box(2)}\nv=0 third`);
await show(a, `meet\n${box(n)}\nv=0 first`);
await show(a, `meet\n${box(2)}\nv=0 fourth`);
await show(a, `join\n${box(2)}`);
"#;

#[test]
fn an_address_replaces_its_own_mailbox_with_all_the_codes_it_may_keep() {
    let said = [
        limit("PER_WHO_KEPT").to_string(),
        "429 enough codes".into(),
        // Its own, waiting: replaced, and the new offer is what is joined.
        "200".into(),
        "200 v=0 second".into(),
        // Its own, answered and read: replaced too.
        "200".into(),
        "200 v=0 answer".into(),
        "200".into(),
        "200 v=0 second".into(),
        "429 enough codes".into(),
        // A mailbox is whose offer it holds: taken by another, it is one fewer here, and one
        // more for whoever would take it.
        "200".into(),
        "200".into(),
        "429 enough codes".into(),
        "200 v=0 third".into(),
    ];
    assert_eq!(play(BOX, &[]), said.join("\n"));
}

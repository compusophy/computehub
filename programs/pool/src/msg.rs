//! What tabs say to each other on a link: one [`Msg`] a data channel message, little-endian in
//! uiwire's writer, its kind's byte first. A message is whole in itself, bounded and named by
//! its kind (an unknown one is dropped), so it could cross any network, as a kernel message
//! could: the link is only the way it goes.

use uiwire::{Out, Reader};

/// The most bytes of one message, and of a chunk's line or answer.
pub const MAX: usize = 64 << 10;

/// A message on a link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Msg {
    /// What the tab has to lend (sent once linked): its name and kind, cores, RAM and storage in
    /// MB (0 when unknown), whether it has a GPU to compute on, and the model it shares (empty:
    /// none), its speed (tenths of a token a second) and its context (tokens; 0 unknown); and
    /// what testing measured ([`crate::test::Measured`]: all 0 until it is tested; `floor`, its
    /// memory is "at least").
    Hello {
        name: String,
        kind: String,
        cores: u16,
        ram_mb: u32,
        quota_mb: u32,
        gpu: bool,
        model: String,
        tok: u32,
        ctx: u32,
        cpu1: u32,
        cpun: u32,
        mem: u32,
        tested: u32,
        floor: bool,
    },
    /// Its workers and how many are busy, the chunks it answered and their fuel (cumulative):
    /// each second while linked.
    Stats {
        workers: u16,
        busy: u16,
        chunks: u32,
        units: u64,
    },
    /// A round trip: the sender's clock, sent back as it came.
    Ping {
        t: u32,
    },
    Pong {
        t: u32,
    },
    /// Measuring the link: filler; the `last` of a run says it ends, and asks the other tab to
    /// send `back` bytes the same way.
    Probe {
        last: bool,
        back: u32,
        fill: Vec<u8>,
    },
    /// The run's bytes the other tab heard, in how many ms.
    Heard {
        bytes: u32,
        ms: u32,
    },
    /// A job starts on the sender: `/bin/<name> work` answers its chunks.
    Job {
        job: u32,
        name: String,
    },
    /// Up to `n` chunks of `job`, please.
    Want {
        job: u32,
        n: u16,
    },
    /// Chunks of `job` for the asker: each its index and line (none: none waiting).
    Give {
        job: u32,
        chunks: Vec<(u32, String)>,
    },
    /// Chunk `index` of `job` answered: the worker's line.
    Done {
        job: u32,
        index: u32,
        out: String,
    },
    /// The job is over: drop its chunks. `used`: how many of the answers this tab sent were the
    /// first for their chunk (the rest were taken back and answered elsewhere first).
    End {
        job: u32,
        used: u32,
    },
    /// A question for the model the other tab shares, the asker's `ask` its name.
    Ask {
        ask: u32,
        text: String,
    },
    /// More of the answer to `ask`, as the model writes it.
    Words {
        ask: u32,
        text: String,
    },
    /// The answer to `ask` is whole: the model's speed, or why it failed (empty: it did not).
    Answered {
        ask: u32,
        tok: u32,
        why: String,
    },
    /// Sent once on a link just paired: the sender's nonce (64 hex digits), half of the secret
    /// the two keep for meeting again ([`crate::hub::bond`]).
    Bond {
        nonce: String,
    },
    /// The sender unlinked this device: forget it too.
    Unbond,
    /// Someone wants the colony to run ([`crate::colony`]), for `left` ms more at the receiver.
    Trail {
        left: u32,
    },
    /// A packing better than any the sender knew, and who found it (their id, a space, a name).
    Find {
        by: String,
        pack: Vec<u8>,
    },
    /// Someone wants the loom to run ([`crate::loom`]), for `left` ms more at the receiver.
    Loom {
        left: u32,
    },
    /// The sender's node keeps the card `name`, of `len` bytes.
    Have {
        name: u64,
        len: u32,
    },
    /// Send the card `name`, please.
    Get {
        name: u64,
    },
    /// The bytes of the card `name` from `at` on: its parts come in order.
    Part {
        name: u64,
        at: u32,
        part: Vec<u8>,
    },
    /// The sender holds the text `name`, of `len` bytes, for its node to learn from, and gives
    /// it to a linked device that asks: only where both said they share text (`crate::loom`).
    Holds {
        name: u64,
        len: u32,
    },
    /// Send the text `name`, please: the sender lacks it.
    Lacks {
        name: u64,
    },
    /// The bytes of the text `name` from `at` on: its parts come in order.
    Piece {
        name: u64,
        at: u32,
        part: Vec<u8>,
    },
    /// The sender has the gift `name`, of `len` bytes: a text someone gave to the public tape
    /// (`crate::loom`), its own person's or one its node keeps.
    Gave {
        name: u64,
        len: u32,
    },
    /// Send the gift `name`, please.
    Take {
        name: u64,
    },
    /// The bytes of the gift `name` from `at` on: its parts come in order.
    Gift {
        name: u64,
        at: u32,
        part: Vec<u8>,
    },
    /// Read this text by the model the receiver shares, please, and say what it thought likely
    /// at each token ([`crate::model::read`]): `ask` is its name between the two, and `form`
    /// the way it is to be said ([`loom::pair::FORM`]). With no text: what the sender asked for
    /// is not to be read after all.
    Read {
        form: u8,
        ask: u32,
        text: Vec<u8>,
    },
    /// What the model thought likely at the next tokens of the text asked for as `ask`: whole
    /// records ([`loom::pair::record`]), from byte `at` of them all on. With none, it is a word
    /// that the text waits its turn or is being read.
    Chances {
        ask: u32,
        at: u32,
        part: Vec<u8>,
    },
    /// The text asked for as `ask` is read: what the model alone spent on it (2,048ths of a
    /// nat), in how many passes and ms; or why it is not (empty: it is).
    Spent {
        ask: u32,
        nats: u64,
        passes: u32,
        ms: u32,
        why: String,
    },
    /// Write on after this text by the model the receiver shares, please, a run of tokens
    /// ([`crate::model::run`]): `ask` is its name between the two, and `form` the way it is to be
    /// said ([`loom::two::FORM`]). With no text: no more of what the sender asked for.
    On {
        form: u8,
        ask: u32,
        text: Vec<u8>,
    },
    /// Of the tokens written so far for `ask` keep the first `kept`, then write `id` (none:
    /// [`crate::model::run::NONE`]) and another run after it.
    Keep {
        ask: u32,
        kept: u32,
        id: u32,
    },
    /// The run asked for ([`loom::two::pack`]); or, with neither, a word that it is being
    /// written; or why none will come.
    Run {
        ask: u32,
        run: Vec<u8>,
        why: String,
    },
}

impl Msg {
    /// Whether the message may cross a public link, one to a stranger's tab: only what keeps a
    /// link alive, what a card needs and what a gift to the public tape needs. Not a trail: a
    /// stranger neither starts nor keeps going a node here. And never the text a device shares
    /// with its person's own devices ([`Msg::Holds`]), nor one it has read or written on by
    /// their model ([`Msg::Read`], [`Msg::On`]): a gift is another message, so that no mistake here can hand a stranger
    /// text no one gave.
    pub fn public(&self) -> bool {
        use Msg::{Gave, Get, Gift, Have, Part, Ping, Pong, Take};
        let card = matches!(self, Have { .. } | Get { .. } | Part { .. });
        let gift = matches!(self, Gave { .. } | Take { .. } | Gift { .. });
        card || gift || matches!(self, Ping { .. } | Pong { .. })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut o = Out(Vec::new());
        match self {
            Msg::Hello {
                name,
                kind,
                cores,
                ram_mb,
                quota_mb,
                gpu,
                model,
                tok,
                ctx,
                cpu1,
                cpun,
                mem,
                tested,
                floor,
            } => {
                o.u8(1).str(name).str(kind).u16(*cores).u32(*ram_mb).u32(*quota_mb);
                o.u8((*gpu).into()).str(model).u32(*tok).u32(*ctx);
                o.u32(*cpu1).u32(*cpun).u32(*mem).u32(*tested).u8((*floor).into())
            }
            Msg::Stats { workers, busy, chunks, units } => {
                o.u8(2).u16(*workers).u16(*busy).u32(*chunks).u64(*units)
            }
            Msg::Ping { t } => o.u8(3).u32(*t),
            Msg::Pong { t } => o.u8(4).u32(*t),
            Msg::Probe { last, back, fill } => o.u8(5).u8((*last).into()).u32(*back).bytes(fill),
            Msg::Heard { bytes, ms } => o.u8(6).u32(*bytes).u32(*ms),
            Msg::Job { job, name } => o.u8(7).u32(*job).str(name),
            Msg::Want { job, n } => o.u8(8).u32(*job).u16(*n),
            Msg::Give { job, chunks } => {
                let o = o.u8(9).u32(*job).len(chunks.len());
                chunks.iter().fold(o, |o, (i, line)| o.u32(*i).str(line))
            }
            Msg::Done { job, index, out } => o.u8(10).u32(*job).u32(*index).str(out),
            Msg::End { job, used } => o.u8(11).u32(*job).u32(*used),
            Msg::Ask { ask, text } => o.u8(12).u32(*ask).str(text),
            Msg::Words { ask, text } => o.u8(13).u32(*ask).str(text),
            Msg::Answered { ask, tok, why } => o.u8(14).u32(*ask).u32(*tok).str(why),
            Msg::Bond { nonce } => o.u8(15).str(nonce),
            Msg::Unbond => o.u8(16),
            Msg::Trail { left } => o.u8(17).u32(*left),
            Msg::Find { by, pack } => o.u8(18).str(by).bytes(pack),
            Msg::Loom { left } => o.u8(19).u32(*left),
            Msg::Have { name, len } => o.u8(20).u64(*name).u32(*len),
            Msg::Get { name } => o.u8(21).u64(*name),
            Msg::Part { name, at, part } => o.u8(22).u64(*name).u32(*at).bytes(part),
            Msg::Holds { name, len } => o.u8(23).u64(*name).u32(*len),
            Msg::Lacks { name } => o.u8(24).u64(*name),
            Msg::Piece { name, at, part } => o.u8(25).u64(*name).u32(*at).bytes(part),
            Msg::Gave { name, len } => o.u8(26).u64(*name).u32(*len),
            Msg::Take { name } => o.u8(27).u64(*name),
            Msg::Gift { name, at, part } => o.u8(28).u64(*name).u32(*at).bytes(part),
            Msg::Read { form, ask, text } => o.u8(29).u8(*form).u32(*ask).bytes(text),
            Msg::Chances { ask, at, part } => o.u8(30).u32(*ask).u32(*at).bytes(part),
            Msg::Spent { ask, nats, passes, ms, why } => {
                o.u8(31).u32(*ask).u64(*nats).u32(*passes).u32(*ms).str(why)
            }
            Msg::On { form, ask, text } => o.u8(32).u8(*form).u32(*ask).bytes(text),
            Msg::Keep { ask, kept, id } => o.u8(33).u32(*ask).u32(*kept).u32(*id),
            Msg::Run { ask, run, why } => o.u8(34).u32(*ask).bytes(run).str(why),
        };
        o.0
    }

    /// Exactly one message, or `None`: malformed, trailing, unknown or over [`MAX`].
    pub fn decode(b: &[u8]) -> Option<Msg> {
        let mut r = Reader(Some(b).filter(|b| b.len() <= MAX)?);
        let m = match r.u8()? {
            1 => Msg::Hello {
                name: label(&mut r)?,
                kind: label(&mut r)?,
                cores: r.u16()?,
                ram_mb: r.u32()?,
                quota_mb: r.u32()?,
                gpu: r.bool()?,
                model: label(&mut r)?,
                tok: r.u32()?,
                ctx: r.u32()?,
                cpu1: r.u32()?,
                cpun: r.u32()?,
                mem: r.u32()?,
                tested: r.u32()?,
                // A tab from before it was said: no floor.
                floor: match r.0.is_empty() {
                    true => false,
                    false => r.bool()?,
                },
            },
            2 => {
                Msg::Stats { workers: r.u16()?, busy: r.u16()?, chunks: r.u32()?, units: r.u64()? }
            }
            3 => Msg::Ping { t: r.u32()? },
            4 => Msg::Pong { t: r.u32()? },
            5 => Msg::Probe { last: r.bool()?, back: r.u32()?, fill: r.bytes()?.to_vec() },
            6 => Msg::Heard { bytes: r.u32()?, ms: r.u32()? },
            7 => Msg::Job { job: r.u32()?, name: r.str()? },
            8 => Msg::Want { job: r.u32()?, n: r.u16()? },
            9 => {
                let (job, n) = (r.u32()?, r.count()?);
                // Each chunk takes at least 8 bytes: a count past that is malformed.
                let n = Some(n).filter(|n| *n <= r.0.len() / 8)?;
                let chunks = (0..n).map(|_| Some((r.u32()?, r.str()?)));
                Msg::Give { job, chunks: chunks.collect::<Option<_>>()? }
            }
            10 => Msg::Done { job: r.u32()?, index: r.u32()?, out: r.str()? },
            11 => Msg::End { job: r.u32()?, used: r.u32()? },
            12 => Msg::Ask { ask: r.u32()?, text: r.str()? },
            13 => Msg::Words { ask: r.u32()?, text: r.str()? },
            14 => Msg::Answered { ask: r.u32()?, tok: r.u32()?, why: r.str()? },
            15 => Msg::Bond { nonce: r.str()? },
            16 => Msg::Unbond,
            17 => Msg::Trail { left: r.u32()? },
            18 => Msg::Find { by: label(&mut r)?, pack: r.bytes()?.to_vec() },
            19 => Msg::Loom { left: r.u32()? },
            20 => Msg::Have { name: r.u64()?, len: r.u32()? },
            21 => Msg::Get { name: r.u64()? },
            22 => Msg::Part { name: r.u64()?, at: r.u32()?, part: r.bytes()?.to_vec() },
            23 => Msg::Holds { name: r.u64()?, len: r.u32()? },
            24 => Msg::Lacks { name: r.u64()? },
            25 => Msg::Piece { name: r.u64()?, at: r.u32()?, part: r.bytes()?.to_vec() },
            26 => Msg::Gave { name: r.u64()?, len: r.u32()? },
            27 => Msg::Take { name: r.u64()? },
            28 => Msg::Gift { name: r.u64()?, at: r.u32()?, part: r.bytes()?.to_vec() },
            29 => Msg::Read { form: r.u8()?, ask: r.u32()?, text: r.bytes()?.to_vec() },
            30 => Msg::Chances { ask: r.u32()?, at: r.u32()?, part: r.bytes()?.to_vec() },
            31 => Msg::Spent {
                ask: r.u32()?,
                nats: r.u64()?,
                passes: r.u32()?,
                ms: r.u32()?,
                why: label(&mut r)?,
            },
            32 => Msg::On { form: r.u8()?, ask: r.u32()?, text: r.bytes()?.to_vec() },
            33 => Msg::Keep { ask: r.u32()?, kept: r.u32()?, id: r.u32()? },
            34 => Msg::Run { ask: r.u32()?, run: r.bytes()?.to_vec(), why: label(&mut r)? },
            _ => return None,
        };
        r.0.is_empty().then_some(m)
    }
}

/// What another device calls something: one line whatever it sent, for a profile keeps it in one.
fn label(r: &mut Reader) -> Option<String> {
    Some(r.str()?.chars().filter(|c| !c.is_control()).collect())
}

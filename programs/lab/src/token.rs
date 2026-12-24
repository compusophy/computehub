//! A strong model and the devices beside it, joined at the model's own tokens.
//!
//! A language model gives chances to tokens, a node of the loom to bytes. Spreading a token's
//! chance over its bytes says how long the token is before it is known, and a mix made so is no
//! fair predictor. Here the devices come to the model instead. At each place the model names
//! its likeliest tokens and its chance for each; a device's voice gives each named token the
//! chance of its bytes in turn ([`loom::write::Writer::ahead`]); and the two are blended among
//! the named tokens only, their total left as the model has it. Every other token keeps the
//! model's chance. So the chances always add up to 1, nothing is read before it comes, and
//! with no voice the bits are the model's own, by its own tokens.

use loom::mix::SHARE;

/// What the model says at one place of a text, and which token came.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    /// The natural logarithm of its chance for the token that came.
    pub came: f32,
    /// Where that token is among the named ones, if it is.
    pub at: Option<usize>,
    /// The bytes of the token that came.
    pub bytes: Vec<u8>,
    /// Whether the place counts: a text's beginning is read, not scored.
    pub scored: bool,
    /// The named tokens: their bytes, and the logarithm of the chance of each.
    pub named: Vec<(Vec<u8>, f32)>,
}

/// What one device says at a place: the logarithm of its chance for each named token, then of
/// its chance for the bytes that came.
pub type Voice = Vec<f32>;

/// How the model and the voice are blended among the named tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Blend {
    /// The model alone.
    Model,
    /// Their chances added, each weighed by what it has predicted, this share handed round.
    Add(f64),
    /// Their chances multiplied, each raised to a power moved by this much after each token.
    Multiply(f64),
}

/// The bits spent on each place of a text, in turn, by the model and `voices` (a device each,
/// a voice a place). The devices are first mixed into one voice, as the loom mixes cards.
pub fn bits(places: &[Place], voices: &[&[Voice]], blend: Blend) -> Vec<f64> {
    let n = voices.len();
    let mut devices = vec![1.0 / n.max(1) as f64; n];
    let (mut add, mut powers) = ([0.5, 0.5], [1.0, 0.0]);
    let mut out = Vec::with_capacity(places.len());
    for (k, place) in places.iter().enumerate() {
        let own = -f64::from(place.came) / std::f64::consts::LN_2;
        let say: Vec<&Voice> = voices.iter().filter_map(|v| v.get(k)).collect();
        if n == 0 || say.len() < n || blend == Blend::Model {
            out.push(own);
            continue;
        }
        let voice: Vec<f64> = (0..=place.named.len())
            .map(|t| devices.iter().zip(&say).map(|(w, v)| w * f64::from(v[t]).exp()).sum())
            .collect();
        match place.at {
            Some(at) => {
                let model = whole(place.named.iter().map(|t| f64::from(t.1).exp()).collect());
                let voice = whole(voice[..place.named.len()].to_vec());
                let joined = match blend {
                    Blend::Add(share) => {
                        let gave = [model[at], voice[at]];
                        let p = add[0] * gave[0] + add[1] * gave[1];
                        for (w, g) in add.iter_mut().zip(gave) {
                            *w = (1.0 - share) * *w * g / p.max(1e-300) + share / 2.0;
                        }
                        p
                    }
                    Blend::Multiply(rate) => {
                        let logs = [&model, &voice]
                            .map(|c| -> Vec<f64> { c.iter().map(|p| p.max(1e-12).ln()).collect() });
                        let sum = |t: usize| powers[0] * logs[0][t] + powers[1] * logs[1][t];
                        let most = (0..model.len()).map(sum).fold(f64::MIN, f64::max);
                        let p = whole((0..model.len()).map(|t| (sum(t) - most).exp()).collect());
                        for (w, l) in powers.iter_mut().zip(&logs) {
                            let mean: f64 = p.iter().zip(l).map(|(p, l)| p * l).sum();
                            *w += rate * (l[at] - mean).clamp(-4.0, 4.0);
                        }
                        p[at]
                    }
                    Blend::Model => model[at],
                };
                out.push(own - (joined.max(1e-300) / model[at].max(1e-300)).log2());
            }
            None => out.push(own),
        }
        // Each device by the chance it gave the bytes that came.
        let came = voice[place.named.len()].max(1e-300);
        for (w, v) in devices.iter_mut().zip(&say) {
            let gave = f64::from(v[place.named.len()]).exp();
            *w = (1.0 - SHARE) * *w * gave / came + SHARE / n as f64;
        }
    }
    out
}

/// `chances` made to add up to 1 (all alike, if they are all nothing).
fn whole(mut chances: Vec<f64>) -> Vec<f64> {
    let all: f64 = chances.iter().sum();
    let alike = 1.0 / chances.len().max(1) as f64;
    chances.iter_mut().for_each(|p| *p = if all > 0.0 { *p / all } else { alike });
    chances
}

/// Places as bytes: what a model said is kept, and read again for every setup.
pub fn write(places: &[Place]) -> Vec<u8> {
    let mut out = Vec::new();
    let run = |out: &mut Vec<u8>, b: &[u8]| {
        out.extend((b.len() as u16).to_le_bytes());
        out.extend(b);
    };
    for p in places {
        out.extend(p.came.to_le_bytes());
        out.extend(p.at.map_or(u16::MAX, |a| a as u16).to_le_bytes());
        out.push(u8::from(p.scored));
        run(&mut out, &p.bytes);
        out.extend((p.named.len() as u16).to_le_bytes());
        for (bytes, log) in &p.named {
            run(&mut out, bytes);
            out.extend(log.to_le_bytes());
        }
    }
    out
}

/// The places `bytes` are, if they are some as [`write`] writes them.
pub fn read(mut bytes: &[u8]) -> Option<Vec<Place>> {
    fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (head, rest) = b.split_at_checked(n)?;
        *b = rest;
        Some(head)
    }
    let short = |b: &mut &[u8]| Some(u16::from_le_bytes(take(b, 2)?.try_into().ok()?));
    let real = |b: &mut &[u8]| Some(f32::from_le_bytes(take(b, 4)?.try_into().ok()?));
    let run = |b: &mut &[u8]| {
        let n = short(b)?;
        Some(take(b, usize::from(n))?.to_vec())
    };
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let b = &mut bytes;
        let came = real(b)?;
        let at = Some(short(b)?).filter(|a| *a != u16::MAX).map(usize::from);
        let scored = take(b, 1)? == [1];
        let own = run(b)?;
        let n = short(b)?;
        let named = (0..n).map(|_| Some((run(b)?, real(b)?))).collect::<Option<Vec<_>>>()?;
        if at.is_some_and(|a| a >= named.len()) {
            return None;
        }
        out.push(Place { came, at, bytes: own, scored, named });
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: [Blend; 3] = [Blend::Add(0.05), Blend::Multiply(0.03), Blend::Model];

    /// A source of three tokens, one far longer than the others, and one the model never
    /// names: every text of six of them, with its true chance.
    fn texts() -> Vec<(f64, Vec<Place>, Vec<Voice>)> {
        let truth: [(&[u8], f64); 4] = [(b"a", 0.4), (b"bcdefghi", 0.3), (b"b", 0.2), (b"z", 0.1)];
        let named: Vec<(Vec<u8>, f32)> =
            truth[..3].iter().map(|t| (t.0.to_vec(), t.1.ln() as f32)).collect();
        // A voice that knows something else, and is wrong.
        let says = [0.1f32, 0.05, 0.6, 0.2];
        let mut out = vec![(1.0, Vec::new(), Vec::new())];
        for k in 0..6 {
            let mut next = Vec::new();
            for (chance, places, voices) in &out {
                for (t, (bytes, p)) in truth.iter().enumerate() {
                    let place = Place {
                        came: p.ln() as f32,
                        at: (t < 3).then_some(t),
                        bytes: bytes.to_vec(),
                        scored: true,
                        named: named.clone(),
                    };
                    // It changes its mind from place to place, never by what is to come.
                    let turn = |i: usize| says[(i + k) % 3].ln();
                    let last = if t < 3 { turn(t) } else { says[3].ln() };
                    let voice = vec![turn(0), turn(1), turn(2), last];
                    let (mut ps, mut vs) = (places.clone(), voices.clone());
                    ps.push(place);
                    vs.push(voice);
                    next.push((chance * p, ps, vs));
                }
            }
            out = next;
        }
        out
    }

    #[test]
    fn with_no_voice_the_bits_are_the_models_own() {
        for (_, places, voices) in texts().iter().step_by(37) {
            let own: Vec<f64> =
                places.iter().map(|p| -f64::from(p.came) / std::f64::consts::LN_2).collect();
            for rule in RULES {
                assert_eq!(bits(places, &[], rule), own);
            }
            assert_eq!(bits(places, &[voices], Blend::Model), own);
        }
    }

    #[test]
    fn the_chances_of_all_texts_add_up_to_one_and_no_voice_betters_the_truth() {
        let texts = texts();
        for rule in RULES {
            for devices in 1..=2 {
                let (mut all, mut mean, mut entropy) = (0.0, 0.0, 0.0);
                for (chance, places, voices) in &texts {
                    let spent: f64 = bits(places, &vec![&voices[..]; devices], rule).iter().sum();
                    all += (-spent).exp2();
                    mean += chance * spent;
                    entropy -= chance * chance.log2();
                }
                assert!((all - 1.0).abs() < 1e-5, "{rule:?}: {all}");
                assert!(mean > entropy - 1e-5, "{rule:?}: {mean} under {entropy}");
            }
        }
    }

    #[test]
    fn a_voice_that_knows_better_saves_bits() {
        // The model finds two tokens alike; the voice knows which comes.
        let named = vec![(b"yes".to_vec(), 0.5f32.ln()), (b"no".to_vec(), 0.5f32.ln())];
        let place =
            Place { came: 0.5f32.ln(), at: Some(0), bytes: b"yes".to_vec(), scored: true, named };
        let (places, voice) = (vec![place; 200], vec![vec![-0.1f32, -3.0, -0.1]; 200]);
        for rule in &RULES[..2] {
            let spent: f64 = bits(&places, &[&voice], *rule).iter().sum();
            assert!(spent < 80.0, "{rule:?}: {spent} of the model's 200");
        }
    }

    #[test]
    fn places_are_kept_as_bytes_and_read_whole_or_not_at_all() {
        let places = &texts()[777].1;
        let bytes = write(places);
        assert_eq!(read(&bytes).as_ref(), Some(places));
        assert_eq!(read(&bytes[..bytes.len() - 1]), None);
    }
}

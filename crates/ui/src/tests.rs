use super::*;
use gfx::{DrawList, Instance, RectF, Rgba};
use theme::mix;

const SANS: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../../../assets/fonts/deferred/Inter-SemiBold.ttf");
const MONO: &[u8] = include_bytes!("../../../assets/fonts/deferred/JetBrainsMono-Regular.ttf");

const WHITE: Rgba = Rgba::hex(0xffffff);
const SANS14: TextStyle = TextStyle::new(FontId::Sans, 14.0, WHITE);
const DUSK: &Theme = &THEMES[0];
const REST: UiState = UiState { hover: None, pressed: None, focused: false, now_ms: 0.0 };

fn ts() -> TextSystem {
    let mut t = TextSystem::new(SANS.to_vec()).unwrap();
    t.set_font(FontId::SansBold, BOLD.to_vec()).unwrap();
    t.set_font(FontId::Mono, MONO.to_vec()).unwrap();
    t
}

/// The instances of `kind` (0 fill, 1 border, 2 shadow, 4 glyph, 5
/// gradient, 6 glow, 7 grain), in `color` if given.
fn find(list: &DrawList, kind: f32, color: Option<Rgba>) -> Vec<Instance> {
    let hit = |i: &&Instance| i.kind == kind && color.is_none_or(|c| i.color == c);
    list.instances().iter().filter(hit).copied().collect()
}

/// Builds one frame in `th` and checks the `Ui` left no clip open.
fn frame<R>(
    t: &mut TextSystem,
    th: &Theme,
    r: RectF,
    st: UiState,
    f: impl FnOnce(&mut Ui) -> R,
) -> (R, DrawList, Vec<Hit>) {
    let (mut list, mut hits) = (DrawList::new(), Vec::new());
    let out = f(&mut Ui::new(&mut list, t, r, &mut hits, st, th));
    assert_eq!(list.clip(), RectF::new(-1e9, -1e9, 2e9, 2e9), "clips left open");
    (out, list, hits)
}

fn state(hover: Option<u32>, pressed: Option<u32>, focused: bool) -> UiState {
    let (hover, pressed) = (hover.map(WidgetId), pressed.map(WidgetId));
    UiState { hover, pressed, focused, now_ms: 0.0 }
}

/// `top` composited over the opaque `under`.
fn over(top: Rgba, under: Rgba) -> Rgba {
    let a = f32::from(top.3) / 255.0;
    let ch = |t: u8, u: u8| (f32::from(t) * a + f32::from(u) * (1.0 - a)).round() as u8;
    Rgba(ch(top.0, under.0), ch(top.1, under.1), ch(top.2, under.2), 255)
}

/// The WCAG 2 contrast ratio of two opaque colors, 1 to 21.
fn contrast(a: Rgba, b: Rgba) -> f32 {
    let lin = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let lum = |c: Rgba| 0.2126 * lin(c.0) + 0.7152 * lin(c.1) + 0.0722 * lin(c.2);
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[test]
fn widgets_stack_with_a_rhythm_and_register_hits() {
    let mut t = ts();
    let rect = RectF::new(100.0, 50.0, 400.0, 600.0);
    let (rs, list, hits) = frame(&mut t, DUSK, rect, REST, |ui| {
        assert_eq!((ui.width(), ui.rect(), ui.cursor()), (360.0, rect, (120.0, 70.0)));
        assert_eq!(ui.theme().name, "Dusk");
        let h = ui.heading("Settings");
        let l = ui.label("Body text");
        ui.space(10.0);
        let b = ui.button(WidgetId(1), "Save");
        let f = ui.text_field(WidgetId(2), "", false, "Name");
        let sm = ui.small("fine print");
        let p = ui.button_primary(WidgetId(3), "Go");
        let (sub, l2, h2) = (ui.subheading("Accent"), ui.label("Violet."), ui.heading("About"));
        ui.set_cursor(120.0, 600.0);
        let fresh = ui.heading("No margin");
        ui.advance_to(700.0);
        ui.advance_to(0.0);
        [h, l, b, f, sm, p, sub, l2, h2, fresh, ui.heading("After custom content")]
    });
    let [h, l, b, f, sm, p, sub, l2, h2, fresh, after] = rs;
    let below = |r: RectF| r.y + r.h;
    // No margin before the first item; SPACING after each, SPACING_MD before a
    // subheading, SPACING_LG before a heading; the larger gap wins.
    assert_eq!((h.x, h.y, h.h), (120.0, 70.0, t.line_height(DUSK.heading())));
    assert_eq!((l.y, b.y, b.h), (below(h) + SPACING, below(l) + SPACING + 10.0, BUTTON_H));
    assert!(b.w > 40.0 && b.w < 100.0 && b.w.fract() == 0.0);
    assert_eq!((f.y, f.w, f.h), (below(b) + SPACING, 360.0, FIELD_H));
    assert_eq!((sm.y, p.y), (below(f) + SPACING, below(sm) + SPACING));
    assert_eq!((sub.y, sub.h), (below(p) + SPACING_MD, t.line_height(DUSK.subheading())));
    assert_eq!((l2.y, h2.y), (below(sub) + SPACING, below(l2) + SPACING_LG));
    assert_eq!((fresh.y, after.y), (600.0, 700.0 + SPACING_LG));
    let got: Vec<(u32, RectF, Sense)> = hits.iter().map(|h| (h.id.0, h.rect, h.sense)).collect();
    assert_eq!(got, [(1, b, Sense::Click), (2, f, Sense::Text), (3, p, Sense::Click)]);
    let top = |x, y| hit_test(&hits, x, y).map(|h| h.id.0);
    assert_eq!((top(b.x + 1.0, b.y + 1.0), top(b.x - 1.0, b.y + 1.0)), (Some(1), None));
    // Everything drew inside the rect's clip, in the theme's colors.
    assert!(list.instances().iter().all(|i| {
        let [x, y, w, h] = i.clip;
        x >= 100.0 && y >= 50.0 && x + w <= 500.0 && y + h <= 650.0
    }));
    let th = DUSK;
    let ink = |c| find(&list, 4.0, Some(c)).len();
    assert_eq!((ink(th.text_faint), ink(th.text_dim), ink(th.accent_text)), (4, 9, 2));
    assert_eq!(find(&list, 0.0, Some(th.surface_lo)).len(), 1);
}

#[test]
fn rows_run_left_to_right() {
    let mut t = ts();
    let rect = RectF::new(0.0, 0.0, 600.0, 400.0);
    let ((row, [a, b, c], after), _, hits) = frame(&mut t, DUSK, rect, REST, |ui| {
        let mut r = [RectF::default(); 3];
        let row = ui.row(|ui| {
            r[0] = ui.button(WidgetId(1), "One");
            r[1] = ui.label("tall\ntext\nhere");
            ui.space(4.0);
            r[2] = ui.button(WidgetId(2), "Two");
        });
        (row, r, ui.label("after"))
    });
    assert_eq!((a.x, a.y), (PAD, PAD));
    assert_eq!((b.x, b.y, b.h), (a.x + a.w + SPACING, PAD, 3.0 * 17.0));
    assert_eq!((c.x, c.y), (b.x + b.w + SPACING + 4.0, PAD));
    assert_eq!(row, RectF::new(PAD, PAD, c.x + c.w - PAD, b.h));
    assert_eq!((after.x, after.y, hits.len()), (PAD, PAD + b.h + SPACING, 2));
    // Nested rows, and custom content with the low-level calls.
    let ((inner, (w, del), below), list, hits) = frame(&mut t, DUSK, rect, REST, |ui| {
        let mut inner = RectF::default();
        ui.row(|ui| {
            ui.label("x");
            inner = ui.row(|ui| {
                ui.button(WidgetId(5), "A");
                ui.button(WidgetId(6), "B");
            });
        });
        let (x, y) = ui.cursor();
        let r = RectF::new(x, y, 50.0, 50.0);
        ui.fill(r, 4.0, WHITE);
        ui.border(r, 4.0, 1.0, WHITE);
        ui.gradient(r, 4.0, WHITE, WHITE);
        ui.raised(r);
        assert!(ui.text(x, y + 20.0, "raw", SANS14) > 0.0);
        ui.list().glow(r, WHITE);
        // A sub-Ui over `r`, unpadded, leaves this one's cursor alone.
        let del = ui.within(r, |ui| (ui.width(), ui.button_danger(WidgetId(8), "Del")));
        assert_eq!(ui.cursor(), (x, y));
        ui.hit(WidgetId(7), r, Sense::Scroll);
        ui.advance_to(y + 50.0);
        (inner, del, ui.label("below"))
    });
    let y = PAD + BUTTON_H + SPACING;
    assert_eq!((inner.h, below.y, w, del.x, del.y), (BUTTON_H, y + 50.0, 50.0, PAD, y));
    assert_eq!(del.w, button_width(&mut t, DUSK, "Del"));
    assert_eq!((hits.len(), hits[3].sense), (4, Sense::Scroll));
    assert!(list.len() >= 10 && find(&list, 5.0, None).len() == 1);
    assert_eq!(find(&list, 0.0, Some(DUSK.surface_hi)).len(), 3);
}

#[test]
fn buttons_draw_their_states_and_hits_clip() {
    let mut t = ts();
    let rect = RectF::new(0.0, 0.0, 300.0, 100.0);
    let (hover, down, away) =
        (state(Some(9), None, false), state(Some(9), Some(9), false), state(None, Some(9), false));
    for th in &THEMES {
        let mut draw = |st: UiState, variant: u8| {
            frame(&mut t, th, rect, st, |ui| match variant {
                0 => ui.button(WidgetId(9), "Ok"),
                1 => ui.button_primary(WidgetId(9), "Ok"),
                _ => ui.button_danger(WidgetId(9), "Ok"),
            })
            .1
        };
        let fill = |list: &DrawList| list.instances()[0].color;
        let plain = [REST, hover, down, away].map(|st| fill(&draw(st, 0)));
        let hi = th.surface_hi;
        assert_eq!(plain, [hi, th.hover(hi), th.pressed(hi), hi], "{}", th.name);
        // Solid buttons (primary, danger) mix their color toward `accent_text`.
        let [primary, danger] = [1, 2].map(|v| [REST, hover, down].map(|st| fill(&draw(st, v))));
        for (fills, c) in [(primary, th.accent), (danger, th.danger)] {
            assert_eq!(fills, [0.0, 0.12, 0.24].map(|s| mix(c, th.accent_text, s)), "{}", th.name);
        }
        // Every state differs visibly from the one before it.
        let far = |x: Rgba, y: Rgba| {
            let d = |p: u8, q: u8| u32::from(p.abs_diff(q));
            d(x.0, y.0) + d(x.1, y.1) + d(x.2, y.2) >= 12
        };
        assert!(far(plain[0], plain[1]) && far(plain[1], plain[2]), "{}", th.name);
        assert!(far(primary[0], primary[1]) && far(primary[1], primary[2]), "{}", th.name);
        // A 1 px border on plain buttons only, a top sheen on both, and the
        // label in the right ink.
        let list = draw(REST, 0);
        assert_eq!(find(&list, 1.0, Some(th.border)).len(), 1);
        let sheen = find(&list, 1.0, Some(th.highlight));
        assert_eq!((sheen.len(), sheen[0].clip[3]), (1, 1.0));
        assert_eq!(find(&list, 4.0, Some(th.text)).len(), 2);
        let list = draw(REST, 1);
        assert!(find(&list, 1.0, Some(th.border)).is_empty());
        assert_eq!(find(&list, 4.0, Some(th.accent_text)).len(), 2);
    }
    // Labels sit with their capitals centered.
    let (b, list, _) = frame(&mut t, DUSK, rect, REST, |ui| ui.button(WidgetId(1), "HI"));
    let g = find(&list, 4.0, None);
    let cap_top = g.iter().map(|i| i.rect[1]).fold(f32::MAX, f32::min);
    let base = g.iter().map(|i| i.rect[1] + i.rect[3]).fold(0.0, f32::max);
    assert!(((cap_top - b.y) - (b.y + b.h - base)).abs() <= 1.0, "{cap_top} {base}");
    let (_, _, hits) = frame(&mut t, DUSK, rect, REST, |ui| {
        ui.push_clip(RectF::new(0.0, 0.0, 300.0, 40.0));
        ui.button(WidgetId(1), "Half"); // y 20..52: clipped at 40
        ui.button(WidgetId(2), "Gone"); // y 60..92: hidden
        ui.push_clip(RectF::new(0.0, 0.0, 10.0, 10.0));
        for _ in 0..3 {
            ui.pop_clip(); // one too many: the Ui's own clip stays
        }
        let r = RectF::new(250.0, 90.0, 99.0, 99.0);
        ui.hit(WidgetId(3), r, Sense::Click);
        ui.push_clip(r); // left open: dropping the Ui pops it
    });
    assert_eq!((hits.len(), hits[0].rect.y, hits[0].rect.h), (2, 20.0, 20.0));
    assert_eq!(hits[1].rect, RectF::new(250.0, 90.0, 50.0, 10.0));
}

#[test]
fn text_fields_scroll_and_show_a_caret() {
    let (mut t, th) = (ts(), DUSK);
    let rect = RectF::new(0.0, 0.0, 200.0, 100.0);
    let mut field = |st, value: &str, has| {
        frame(&mut t, DUSK, rect, st, |ui| ui.text_field(WidgetId(1), value, has, "Search"))
    };
    let focused = state(None, None, true);
    let caret = |list: &DrawList| find(list, 0.0, Some(th.accent)).first().copied();
    // Short, focused: text from the left, caret right after it, an accent
    // ring 1.5 px (2 device px at 1x) and a halo outside it.
    let (f, list, _) = field(focused, "hi", true);
    let c = caret(&list).expect("a caret");
    assert_eq!((c.rect[2], c.rect[3], list.instances()[0].color), (2.0, 17.0, th.surface_lo));
    let ring = find(&list, 1.0, Some(th.accent));
    assert_eq!((ring.len(), ring[0].p0, ring[0].rect), (1, 2.0, [f.x, f.y, f.w, f.h]));
    let halo = find(&list, 1.0, Some(th.accent.with_alpha(35)));
    assert_eq!((halo.len(), halo[0].rect[0], halo[0].p0), (1, f.x - 3.0, 3.0));
    assert_eq!(find(&list, 4.0, Some(th.text)).len(), 2);
    let text_end = c.rect[0];
    // A focused field in an unfocused window, or an unfocused field: no
    // caret, a 1 px border that doubles its alpha under the pointer.
    let (_, list, _) = field(REST, "hi", true);
    assert!(caret(&list).is_none() && find(&list, 1.0, Some(th.border))[0].p0 == 1.0);
    let (_, list, _) = field(state(Some(1), None, true), "", false);
    assert!(caret(&list).is_none());
    assert_eq!(find(&list, 1.0, Some(th.border.with_alpha(40))).len(), 1);
    assert_eq!(find(&list, 4.0, Some(th.text_faint)).len(), "Search".len());
    // Long: the end stays in view with the caret at the right edge, and the
    // start scrolls out of the clip.
    let long = "a fairly long value that cannot fit in the field";
    let (f, list, _) = field(focused, long, true);
    let [cx, _, cw, _] = caret(&list).unwrap().rect;
    assert!(cx + cw <= f.x + f.w - 12.0 + 0.5 && cx > f.x + f.w - 24.0);
    let g = find(&list, 4.0, None);
    assert!(g.len() < long.chars().filter(|c| *c != ' ').count());
    assert!(g.iter().all(|i| i.clip[0] == f.x + 12.0));
    assert!((text_end - (f.x + 12.0 + t.measure("hi", SANS14))).abs() <= 0.5);
}

#[test]
fn labels_wrap_to_the_content_width() {
    let mut t = ts();
    let rect = RectF::new(0.0, 0.0, 240.0, 1000.0); // content 200 wide
    let text = "Wrapping keeps every line inside the window, between words.\nA new paragraph.";
    let (r, list, _) = frame(&mut t, DUSK, rect, REST, |ui| ui.label(text));
    let lines = t.wrap(text, SANS14, 200.0);
    assert!(lines.len() >= 4 && r.w <= 200.0 && r.h == lines.len() as f32 * 17.0);
    let g = find(&list, 4.0, None);
    assert!(g.iter().all(|i| i.rect[0] >= 20.0 && i.rect[0] + i.rect[2] <= 221.0));
    let mut rows: Vec<i32> = g.iter().map(|i| (i.rect[1] as i32 - 20) / 17).collect();
    rows.dedup();
    assert_eq!(rows.len(), lines.len());
    // Lines outside the clip are measured but not drawn.
    let short = RectF::new(0.0, 0.0, 240.0, 50.0);
    let (r2, list, _) = frame(&mut t, DUSK, short, REST, |ui| ui.label(text));
    let shown = find(&list, 4.0, None);
    assert!(r2 == r && !shown.is_empty() && shown.len() < g.len());
    assert!(shown.iter().all(|i| i.rect[1] < 50.0));
    // Any style wraps the same way.
    let (r3, list, _) = frame(&mut t, DUSK, rect, REST, |ui| ui.wrapped(text, SANS14));
    assert_eq!((r3, find(&list, 4.0, Some(WHITE)).len()), (r, g.len()));
}

#[test]
fn cards_hold_their_content() {
    let (mut t, th) = (ts(), DUSK);
    let rect = RectF::new(0.0, 0.0, 400.0, 600.0);
    let mut runs = 0;
    let ((card, [label, button], after), list, hits) =
        frame(&mut t, DUSK, rect, state(Some(4), None, false), |ui| {
            ui.label("before");
            let mut inner = [RectF::default(); 2];
            let card = ui.card(|ui| {
                runs += 1;
                inner = [ui.label("Inside"), ui.button(WidgetId(4), "Apply")];
            });
            (card, inner, ui.label("after"))
        });
    assert_eq!(runs, 2);
    assert_eq!((card.x, card.y, card.w), (PAD, PAD + 17.0 + SPACING, 360.0));
    assert_eq!((label.x, label.y), (card.x + CARD_PAD, card.y + CARD_PAD));
    assert_eq!(button.y, label.y + 17.0 + SPACING);
    assert_eq!(card.h, CARD_PAD + 17.0 + SPACING + BUTTON_H + CARD_PAD);
    assert_eq!(after.y, card.y + card.h + SPACING);
    // One hit (the measuring run's are dropped), the button hovered, and
    // the card's fill under its content.
    assert_eq!((hits.len(), hits[0].id, hits[0].rect), (1, WidgetId(4), button));
    let at = |c: Rgba| list.instances().iter().position(|i| i.kind == 0.0 && i.color == c);
    let fill = at(th.surface_hi).unwrap();
    let card_fill = &list.instances()[fill];
    assert_eq!((card_fill.rect, card_fill.radius), ([card.x, card.y, card.w, card.h], RADIUS_LG));
    assert!(at(th.hover(th.surface_hi)).unwrap() > fill);
    let inside = |i: &Instance| i.kind == 4.0 && i.rect[1] >= card.y;
    assert!(list.instances().iter().position(inside).unwrap() > fill);
    assert_eq!(find(&list, 1.0, Some(th.border)).len(), 2);
    // An empty card is just its padding.
    let (empty, _, _) = frame(&mut t, DUSK, rect, REST, |ui| ui.card(|_| {}));
    assert_eq!(empty.h, 2.0 * CARD_PAD);
}

#[test]
fn a_recording_frame_keeps_text_once_and_the_marks() {
    let mut t = ts();
    let (mut list, mut hits) = (DrawList::recording(), Vec::new());
    let r = RectF::new(0.0, 0.0, 400.0, 300.0);
    let mut ui = Ui::new(&mut list, &mut t, r, &mut hits, state(None, None, true), DUSK);
    // A card's measuring run records nothing; a field marks itself a textbox with its value.
    ui.card(|ui| _ = ui.button(WidgetId(4), "Apply"));
    ui.text_field(WidgetId(5), "", true, "Name");
    ui.text_field(WidgetId(6), "Ada", false, "Name");
    ui.mark(WidgetId(4), sem::TAB, sem::SELECTED, "");
    drop(ui);
    let sem = list.take_sem().unwrap();
    let runs: Vec<&str> = sem.runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!((runs, hits.len()), (vec!["Apply", "Name", "Ada"], 3));
    let marks: Vec<_> = sem.marks.iter().map(|m| (m.id, m.role, m.flags, &*m.value)).collect();
    assert_eq!(marks, [(5, sem::TEXTBOX, sem::FOCUSED, ""), (6, 5, 0, "Ada"), (4, 2, 1, "")]);
    // Elsewhere a mark is nothing.
    let (_, list, _) = frame(&mut t, DUSK, r, REST, |ui| ui.mark(WidgetId(1), 1, 1, "x"));
    assert!(list.sem().is_none() && list.is_empty());
}

#[test]
fn everything_lands_on_device_pixels() {
    let mut t = ts();
    t.set_dpr(1.5);
    let rect = RectF::new(10.3, 20.7, 401.0, 900.0);
    let (rects, list, _) = frame(&mut t, DUSK, rect, state(None, None, true), |ui| {
        let mut out = vec![ui.heading("Title"), ui.label("text")];
        out.push(ui.button(WidgetId(1), "Odd width"));
        out.push(ui.text_field(WidgetId(2), "value", true, ""));
        out.push(ui.card(|ui| _ = ui.small("in a card")));
        out
    });
    let on_grid = |v: f32| ((v * 1.5).round() - v * 1.5).abs() < 1e-3;
    for r in &rects {
        assert!([r.x, r.y, r.x + r.w, r.y + r.h].into_iter().all(on_grid), "{r:?}");
    }
    for i in list.instances().iter().filter(|i| i.kind == 1.0) {
        assert!(on_grid(i.p0), "stroke {}", i.p0);
    }
}

#[test]
fn themes_are_complete_readable_and_glow() {
    assert_eq!(THEMES.map(|t| t.name), ["Dusk", "Dawn", "Mono Dark", "Mono Light"]);
    assert_eq!(THEMES.map(|t| t.dark), [true, false, true, false]);
    // Any case; Mono (Mono Dark's name before Mono Light) and unknown names are the default;
    // Midnight (Dusk's before Dawn's pair) is Dusk.
    let names = [
        ("dusk", 0),
        ("Midnight", 0),
        ("dawn", 1),
        ("MONO DARK", 2),
        ("mono light", 3),
        ("Mono", 2),
        ("", 2),
        ("x", 2),
    ];
    for (name, want) in names {
        assert_eq!(theme(name), &THEMES[want], "{name}");
    }
    assert_eq!((THEMES[0].grain, THEMES[1].grain), (9, 6));
    assert_eq!((THEMES[0].base, THEMES[1].accent), (Rgba::hex(0x07080c), Rgba::hex(0x5b5bd6)));
    assert_eq!(THEMES[0].glows[0].color, Rgba::hex(0x6d5cff).with_alpha(90));
    assert_eq!((THEMES[1].glows[2].cy, THEMES[1].glows[2].rx), (0.98, 0.60));
    let [.., dark, light] = &THEMES;
    for mono in [dark, light] {
        assert!(mono.glows.iter().all(|g| g.color.3 == 0) && mono.grain == 5, "{}", mono.name);
    }
    // Mono Light is Mono Dark turned over: its accent black, white on it. Its bright black, a
    // canvas's gray, stands apart from the ink, the dim ink and silver (its faint), as on Mono Dark.
    assert_eq!((light.accent, light.accent_text), (dark.accent_text, dark.accent));
    let gray = [light.text, light.text_dim, light.text_faint].map(|c| contrast(c, light.ansi[8]));
    assert!(gray[0] >= 2.0 && gray[1] >= 1.4 && gray[2] >= 2.0, "{gray:?}");
    for th in &THEMES {
        assert_eq!(theme(th.name), th);
        // The text ramp in order, each step well apart; selected text, hairlines and, on a
        // light base, shadows still seen.
        let s = over(th.surface, th.base);
        let ramp = [th.text, th.text_dim, th.text_faint].map(|c| contrast(c, s));
        let n = th.name;
        assert!(ramp[0] > 2.0 * ramp[1] && ramp[1] > 1.5 * ramp[2] && ramp[2] >= 2.0, "{n}");
        assert!(contrast(th.text, over(th.selection, s)) >= 7.0, "{n} selection");
        assert!(contrast(over(th.border, s), s) >= 1.2, "{n} border");
        assert!(th.dark || contrast(over(th.shadow, th.base), th.base) >= 1.5, "{n} shadow");
        // The surface over the base, and over the base lit by each glow at
        // its peak: every text tone stays readable on all of them.
        let lit = th.glows.iter().map(|g| over(g.color, th.base));
        for under in std::iter::once(th.base).chain(lit) {
            let (s, n) = (over(th.surface, under), th.name);
            assert!(contrast(th.text, s) >= 7.0, "{n} text {}", contrast(th.text, s));
            assert!(contrast(th.text_dim, s) >= 3.5, "{n} dim {}", contrast(th.text_dim, s));
            for (i, &c) in th.ansi.iter().enumerate() {
                let need = if i % 8 == 0 { [1.25, 3.0][i / 8] } else { 4.5 };
                assert!(contrast(c, s) >= need, "{n} ansi {i} {}", contrast(c, s));
            }
        }
        let on_accent = contrast(th.accent_text, th.accent);
        assert!(on_accent >= 4.5, "{} accent {on_accent}", th.name);
        assert!(contrast(th.text, th.surface_hi) >= 7.0 && contrast(th.text, th.surface_lo) >= 7.0);
        assert!(th.surface.3 > 0 && th.glass.3 < th.surface.3 && th.shadow.3 > 0);
    }
    let mut list = DrawList::new();
    let screen = RectF::new(0.0, 0.0, 1000.0, 500.0);
    THEMES[0].draw_backdrop(&mut list, screen, 1.0);
    let i = list.instances();
    let kinds: Vec<f32> = i.iter().map(|i| i.kind).collect();
    assert_eq!(kinds, [0.0, 6.0, 6.0, 6.0, 7.0]);
    assert_eq!((i[0].rect, i[0].color), ([0.0, 0.0, 1000.0, 500.0], THEMES[0].base));
    // Violet at (0.18, 0.22) with radii (0.55, 0.50): a 1100 x 500 px box.
    let near = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3);
    assert!(near(i[1].rect, [180.0 - 550.0, 110.0 - 250.0, 1100.0, 500.0]), "{:?}", i[1].rect);
    assert_eq!(i[1].color, THEMES[0].glows[0].color);
    assert_eq!((i[4].rect, i[4].color.3), ([0.0, 0.0, 1000.0, 500.0], 9));
    list.clear();
    THEMES[2].draw_backdrop(&mut list, screen, 1.0);
    let kinds: Vec<f32> = list.instances().iter().map(|i| i.kind).collect();
    assert_eq!(kinds, [0.0, 7.0]);
}

#[test]
fn icon_tiles_are_readable_and_crisp() {
    // Every theme's glyph ink reads on both ends of its tile (3:1) for any hue.
    let hues = [0xff0000, 0xffff00, 0x00ff00, 0x00ffff, 0x0000ff, 0xff00ff, 0xffffff, 0x000000];
    let more = [0x808080, 0x2dd4bf, 0x8b7bff, 0xf59e0b, 0x64748b].map(Rgba::hex);
    let all: Vec<Rgba> =
        hues.map(Rgba::hex).into_iter().chain(more).chain((0..12).map(theme::app_tint)).collect();
    for th in &THEMES {
        for &hue in &all {
            let [top, bottom, ink] = th.icon_colors(hue);
            let (a, b) = (contrast(ink, top), contrast(ink, bottom));
            assert!(a >= 3.0 && b >= 3.0, "{} {hue:?}: {a} {b}", th.name);
        }
    }
    // Mono Dark and Mono Light are monochrome and flat (Light's tiles white over its pale
    // base); Dusk casts a shadow and fades its tiles.
    let (mono, hue, mut t) = (&THEMES[2], Rgba::hex(0x2dd4bf), ts());
    assert_eq!(mono.icon_colors(hue), [mono.surface_hi, mono.surface_hi, mono.text]);
    let (light, white) = (&THEMES[3], Rgba::hex(0xffffff));
    assert_eq!((light.icon_colors(hue), light.icon.shadow), ([white, white, light.text], 0));
    t.set_dpr(1.5);
    let tile = |t: &mut TextSystem, th: &Theme| {
        let mut list = DrawList::new();
        icon::tile(&mut list, t, RectF::new(10.2, 20.1, 50.0, 44.0), icon::Glyph::Cog, hue, th);
        list
    };
    let kinds = |l: &DrawList| l.instances().iter().map(|i| i.kind).collect::<Vec<_>>();
    let (list, lit) = (tile(&mut t, mono), tile(&mut t, DUSK));
    assert_eq!((kinds(&list), kinds(&lit)), (vec![0.0, 1.0, 4.0], vec![2.0, 5.0, 1.0, 4.0]));
    // The tile: a 44 px square on device pixels, centered; the glyph inside, in ink.
    let (i, d) = (list.instances(), |v: f32| (v * 1.5 - (v * 1.5).round()).abs() < 1e-3);
    let ([x, y, w, h], [gx, gy, gw, gh]) = (i[0].rect, i[2].rect);
    assert!(d(x) && d(y) && w == 44.0 && h == 44.0 && (x - 13.2).abs() <= 0.5, "{:?}", i[0].rect);
    assert!(gx > x && gy > y && gx + gw < x + w && gy + gh < y + h && i[2].color == mono.text);
    // A second tile of the glyph rasterizes nothing new.
    t.atlas_mut().take_dirty();
    assert!(
        tile(&mut t, mono).instances()[2].uv == i[2].uv && t.atlas_mut().take_dirty().is_none()
    );
    // A `.app` file's tile: the same plate, its seed's sigil in the ink; each seed its own.
    let sigil = |t: &mut TextSystem, seed| {
        let mut list = DrawList::new();
        icon::sigil_tile(&mut list, t, RectF::new(10.2, 20.1, 50.0, 44.0), seed, hue, mono);
        list
    };
    let (a, b) = (sigil(&mut t, 1), sigil(&mut t, 2));
    assert_eq!(
        (kinds(&a), a.instances()[0].rect, a.instances()[2].color),
        (kinds(&list), [x, y, w, h], mono.text)
    );
    assert!(a.instances()[2].uv != b.instances()[2].uv && a.instances()[2].uv != i[2].uv);
    // Its mark: a sigil's tile as sigil_tile draws it; a made icon's, the same plate, its glyph.
    let mark = |t: &mut TextSystem, m: icon::Mark| {
        let mut list = DrawList::new();
        icon::mark_tile(&mut list, t, RectF::new(10.2, 20.1, 50.0, 44.0), &m, hue, mono);
        list
    };
    let x = icon::Made::parse(b"line 5 5 19 19 line 5 19 19 5").unwrap();
    let (s, m) = (mark(&mut t, icon::Mark::Sigil(1)), mark(&mut t, icon::Mark::Made(x)));
    assert_eq!(s.instances(), a.instances());
    assert_eq!((kinds(&m), m.instances()[..2].to_vec()), (kinds(&a), a.instances()[..2].to_vec()));
    let made = m.instances()[2];
    assert!(made.color == mono.text && made.uv != a.instances()[2].uv && made.uv != i[2].uv);
}

#[test]
fn palettes_and_keys() {
    let th = &THEMES[1];
    assert_eq!((th.xterm(1), th.xterm(15), th.xterm(4)), (th.ansi[1], th.ansi[15], th.ansi[4]));
    let cube = [(16, 0x000000), (21, 0x0000ff), (196, 0xff0000)];
    let more = [(208, 0xff8700), (110, 0x87afd7), (231, 0xffffff)];
    let grays = [(232, 0x080808), (244, 0x808080), (255, 0xeeeeee)];
    for (i, rgb) in cube.into_iter().chain(more).chain(grays) {
        assert_eq!((th.xterm(i), THEMES[0].xterm(i)), (Rgba::hex(rgb), Rgba::hex(rgb)), "{i}");
    }
    assert_ne!(theme::app_tint(1), theme::app_tint(2));
    let (a, b) = (Rgba(0, 100, 200, 255), Rgba(255, 0, 100, 55));
    assert_eq!((mix(a, b, 0.0), mix(a, b, 1.0), mix(a, b, 2.0)), (a, b, b));
    assert_eq!(mix(a, b, 0.5), Rgba(128, 50, 150, 155));
    let wash = [DUSK.wash(false), DUSK.wash(true)];
    assert_eq!(wash, [DUSK.text.with_alpha(16), DUSK.text.with_alpha(26)]);
    let k = Key::from_code;
    let char_of = |code| if let Key::Char(c) = k(code) { c } else { '?' };
    assert_eq!(["KeyA", "KeyZ", "Digit0", "Numpad9"].map(char_of), ['a', 'z', '0', '9']);
    assert_eq!((k("Enter"), k("NumpadEnter"), k("ArrowUp")), (Key::Enter, Key::Enter, Key::Up));
    assert_eq!((k("PageDown"), k("F1"), k("F24")), (Key::PageDown, Key::F(1), Key::F(24)));
    assert_eq!((k("Space"), k("Insert")), (Key::Space, Key::Insert));
    for code in "F25 F0 F01 F+1 F Fn Keya KeyAB NumpadAdd Minus ".split(' ') {
        assert_eq!(k(code), Key::Other, "{code}");
    }
}

struct Echo(u8);

impl App for Echo {
    fn title(&self) -> String {
        format!("Echo {}", self.0)
    }
    fn draw(&mut self, ui: &mut Ui<'_>) {
        ui.button(WidgetId(1), "Click");
    }
    fn event(&mut self, ev: AppEvent, cx: &mut Cx<'_>) -> bool {
        if ev != AppEvent::Click(WidgetId(1)) {
            return false;
        }
        self.0 += 1;
        cx.vfs.write("/tmp/clicks", &[self.0]).unwrap();
        cx.open("about");
        true
    }
}

#[test]
fn apps_and_their_context() {
    let mut app: Box<dyn App> = Box::new(Echo(0));
    assert!(!app.wants_text_input() && app.preferred_size().is_none());
    assert_eq!(app.icon(), AppIcon { glyph: icon::Glyph::Window, hue: Rgba::hex(0x64748b) });
    let mut t = ts();
    let rect = RectF::new(0.0, 0.0, 300.0, 200.0);
    let (_, _, hits) = frame(&mut t, DUSK, rect, REST, |ui| app.draw(ui));
    let mut fs = vfs::Vfs::new();
    let mut kernel = kernel::Kernel::new();
    let mut cx = Cx::new(&mut fs, &mut kernel, 5.0);
    assert!(!app.event(AppEvent::Focus(true), &mut cx));
    assert!(app.event(AppEvent::Click(hits[0].id), &mut cx));
    cx.close_self();
    cx.load_fallback_fonts();
    cx.set_theme("Mono Light");
    // Preferences: the AI model's shows in the status at once, others only leave.
    cx.pref(AI_MODEL, "m");
    cx.pref("dock", "left");
    let want = "[Open { name: \"about\", floating: false }, CloseSelf, LoadFallbackFonts, \
        SetTheme(\"Mono Light\"), Pref { key: \"ai.model\", value: \"m\" }, \
        Pref { key: \"dock\", value: \"left\" }]";
    assert_eq!(format!("{:?}", cx.take_requests()), want);
    assert!(cx.take_requests().is_empty() && cx.now_ms == 5.0);
    assert_eq!(cx.ai, AiStatus { model: "m".into(), ..AiStatus::default() });
    cx.pref(REPORTS, "off");
    assert!(cx.ai.reports_off && !cx.ai.held && cx.grain);
    cx.pref(GRAIN, "off");
    assert!(!cx.grain);
    assert_eq!(fs.read("/tmp/clicks"), Ok(&[1][..]));
    assert_eq!(app.title(), "Echo 1");
}

/// What the owner offers shows faint after the caret while the caret is where it is for, at a
/// line's end; Tab types it; any edit, or a caret elsewhere, and it is gone.
#[test]
fn code_shows_what_is_offered_and_tab_types_it() {
    let mut t = ts();
    let mut c = Code::new("let total = pr\nlabel x;", 1);
    let rect = RectF::new(10.0, 10.0, 300.0, 120.0);
    // What is offered, and the faint glyphs drawn.
    let mut shown = |c: &mut Code| -> (Option<String>, usize) {
        let (_, list, _) = frame(&mut t, DUSK, rect, state(None, None, true), |ui| {
            c.draw(ui, WidgetId(4), rect, false, true);
        });
        (c.offered().map(String::from), find(&list, 4.0, Some(DUSK.text_faint)).len())
    };
    c.ed.set_caret(0, 14);
    assert_eq!(shown(&mut c), (None, 0));
    c.set_offer(14, "ice * count;");
    // Ten glyphs: the blanks draw nothing.
    assert_eq!(shown(&mut c), (Some("ice * count;".into()), 10));
    // Not where the caret is elsewhere, nor with text selected, nor inside a line.
    c.ed.set_caret(1, 0);
    assert_eq!(shown(&mut c), (None, 0));
    c.ed.set_caret(0, 14);
    c.select_all();
    assert_eq!(c.offered(), None);
    c.ed.select(false);
    c.ed.set_caret(0, 14);
    c.set_offer(4, "x");
    c.ed.set_caret(0, 4);
    assert_eq!(c.offered(), None);
    // Tab types it, as one edit, and it is gone; Tab again is two spaces.
    c.set_offer(14, "ice * count;");
    c.ed.set_caret(0, 14);
    let v = c.version;
    assert_eq!(c.key(Key::Tab, false), Some(true));
    assert_eq!((c.ed.text(), c.version), ("let total = price * count;\nlabel x;".into(), v + 1));
    assert_eq!(c.offered(), None);
    assert_eq!(c.key(Key::Tab, false), Some(true));
    assert!(c.ed.text().starts_with("let total = price * count;  \n"));
    // A press on what is offered types it (a phone has no Tab); a press beside it, or on
    // another line, places the caret as ever.
    let mut p = Code::new("let total = pr\nlabel x;", 1);
    let offered = |p: &mut Code| {
        p.ed.select(false);
        p.ed.set_caret(0, 14);
        p.set_offer(14, "ice;");
    };
    offered(&mut p);
    shown(&mut p);
    // The text begins 6 px inside the well, a cell 8 px wide and a row 17 high.
    let at = |col: f32, row: f32| (10.0 + 6.0 + 8.0 * col, 10.0 + 6.0 + 17.0 * row);
    assert!(
        !p.click(at(19.0, 0.5).0, at(19.0, 0.5).1) && !p.click(at(15.0, 1.5).0, at(15.0, 1.5).1)
    );
    assert_eq!((p.ed.text(), p.version), ("let total = pr\nlabel x;".into(), 1));
    offered(&mut p);
    shown(&mut p);
    assert!(p.click(at(15.5, 0.5).0, at(15.5, 0.5).1));
    assert_eq!((p.ed.text(), p.version), ("let total = price;\nlabel x;".into(), 2));
    assert!(p.offered().is_none() && p.ed.caret() == (0, 18));
    // Typing withdraws an offer, and so does undoing.
    c.set_offer(c.ed.at(), "more");
    assert!(c.offered().is_some() && c.insert("x") && c.offered().is_none());
    c.set_offer(c.ed.at(), "more");
    assert!(c.undo() && c.offered().is_none());
}

#[test]
fn code_edits_scrolls_and_colors_its_spans() {
    let mut t = ts();
    let mut c = Code::new("let a = \"s\";\n  x", 1);
    c.set_spans(&[(0, 3, 1), (8, 3, 2), (15, 1, 7)]);
    let rect = RectF::new(10.0, 10.0, 300.0, 120.0);
    let (_, list, hits) = frame(&mut t, DUSK, rect, state(None, None, true), |ui| {
        c.draw(ui, WidgetId(4), rect, true, true);
    });
    assert_eq!(hits, [Hit { id: WidgetId(4), rect, sense: Sense::Text }]);
    let th = DUSK;
    let ink = |c| find(&list, 4.0, Some(c)).len();
    // `let` in the accent, `"s"` green, the gutter's 1 and 2, an underline.
    assert_eq!((ink(th.accent), ink(th.ansi[2]), ink(th.text_dim) + ink(th.text_faint)), (3, 3, 2));
    assert_eq!(find(&list, 0.0, Some(th.danger)).len(), 1);
    // Edits move the version on; caret keys do not; others are not taken.
    let v = c.version;
    c.ed.set_caret(1, 3);
    let keys = [Key::Enter, Key::Left, Key::F(2)].map(|k| (c.key(k, false), c.version - v));
    assert_eq!(keys, [(Some(true), 1), (Some(false), 1), (None, 1)]);
    assert!(c.insert("\ty") && !c.insert("\r"));
    assert_eq!((c.ed.text(), c.version), ("let a = \"s\";\n  x\n   y ".to_string(), v + 2));
    // Lines whose text is unchanged keep their colors, at the same place
    // from the top or from the bottom; the edited line has none.
    let kept = [(0, "let a = \"s\";"), (1, "  x")].map(|(i, l)| c.runs(i, 3, l));
    assert_eq!(kept, [&[(0, 3, 1), (8, 11, 2)][..], &[(2, 3, 7)]]);
    let mut d = Code::new("a\nb", 1);
    d.set_spans(&[(0, 1, 1), (2, 1, 3)]);
    d.insert("\n");
    let kept = [(0, ""), (1, "a"), (2, "b")].map(|(i, l)| d.runs(i, 3, l));
    assert_eq!(kept, [&[][..], &[(0, 1, 1)], &[(0, 1, 3)]]);
    // Past CODE_MAX nothing is added, but text can still go.
    c.set_text(&"x".repeat(CODE_MAX + 2), 9);
    assert!(!c.insert("y"));
    c.ed.set_caret(0, 1);
    assert_eq!(
        (c.key(Key::Backspace, false), c.ed.len(), c.version),
        (Some(true), CODE_MAX + 1, 10)
    );
    // Arrows wrap at line ends; Up and Down keep the column they aim for and
    // stop at the first line's start and the last line's end.
    use Key::*;
    let mut c = Code::new("abcdef\nab\nabcdef", 0);
    c.ed.set_caret(0, 6);
    let keys = [Right, Left, Left, Down, Down, Down, Right, Home, Left, Up, Up, Left, End];
    let carets = keys.map(|k| c.key(k, false).map(|_| c.ed.caret()));
    let lines = [1, 0, 0, 1, 2, 2, 2, 2, 1, 0, 0, 0, 0];
    let cols = [0, 6, 5, 2, 5, 6, 6, 0, 2, 2, 0, 0, 6];
    let want: Vec<_> = lines.into_iter().zip(cols).map(Some).collect();
    assert_eq!((carets.to_vec(), c.version), (want, 0));
    // A press puts the caret at the nearest char boundary on the grid of 8 x
    // 17 px cells from (16, 16), clamped into the text.
    let mut c = Code::new("state x = 1;\nlabel x;", 0);
    frame(&mut t, DUSK, rect, REST, |ui| c.draw(ui, WidgetId(4), rect, false, false));
    let at = [(3.4, 1.5), (3.6, 0.3), (99.0, 9.0), (-1.0, -1.0), (f32::NAN, 1.2)].map(|(x, y)| {
        c.click(16.0 + 8.0 * x, 16.0 + 17.0 * y);
        c.ed.caret()
    });
    assert_eq!(at, [(1, 3), (0, 4), (1, 8), (0, 0), (1, 0)]);
    // The wheel scrolls whole rows, and a press lands on the rows in view.
    let mut c = Code::new(&"line\n".repeat(50), 0);
    frame(&mut t, DUSK, rect, REST, |ui| c.draw(ui, WidgetId(4), rect, false, false));
    assert!(c.contains(20.0, 20.0) && !c.contains(5.0, 5.0));
    assert!(c.wheel(1000.0) && !c.wheel(f32::NAN));
    assert!(c.top > 40 && c.ed.caret().0 >= c.top);
    c.click(10.0 + 6.0, 10.0 + 6.0);
    assert_eq!(c.ed.caret(), (c.top, 0));
}

#[test]
fn code_selects_by_keys_and_drags_and_undoes_its_edits() {
    use Key::*;
    let mut t = ts();
    let rect = RectF::new(10.0, 10.0, 300.0, 120.0);
    let mut c = Code::new("state x = 1;\nlabel x;", 3);
    // A move with Shift selects from where the caret was, across lines and back past it;
    // without it the selection ends (Right: at its end), and none of it is an edit.
    c.ed.set_caret(0, 6);
    let keys = [(Right, true), (End, true), (Down, true), (Home, true), (PageUp, true)];
    let picked = keys.map(|(k, shift)| (c.key(k, shift), c.selected().to_string()).1);
    assert_eq!(picked, ["x", "x = 1;", "x = 1;\nlabel x;", "x = 1;\n", "state "]);
    let ended = (c.key(Right, false), c.selected().to_string(), c.ed.caret(), c.version);
    assert_eq!(ended, (Some(false), String::new(), (0, 6), 3));
    c.select_all();
    assert_eq!((c.selected(), c.ed.caret()), ("state x = 1;\nlabel x;", (1, 8)));
    c.key(Left, false);
    assert_eq!(c.ed.caret(), (0, 0));
    // What is typed takes the selection's place, one edit; a run of typing is one step to undo,
    // up to a space, and the undo gives back the text, the caret and what was selected.
    c.ed.set_caret(0, 6);
    c.key(Right, true);
    for ch in "yab c".chars() {
        // (As the page sends it: each character's key, which is none of the editor's, then it.)
        assert!(c.key(Char(ch), false).is_none() && c.insert(&ch.to_string()));
    }
    assert_eq!((c.ed.text().as_str(), c.version), ("state yab c = 1;\nlabel x;", 8));
    let back = [(); 3].map(|()| (c.undo(), c.ed.text(), c.selected().to_string(), c.version));
    let was = |text: &str, picked: &str, v| (true, text.to_string(), picked.to_string(), v);
    let all = "state yab c = 1;\nlabel x;";
    assert_eq!(
        back[..2],
        [was("state yab  = 1;\nlabel x;", "", 9), was("state x = 1;\nlabel x;", "x", 10)]
    );
    assert_eq!(back[2], (false, "state x = 1;\nlabel x;".to_string(), "x".to_string(), 10));
    // Undone edits are done again in turn (an edit each: a version), until the next edit.
    let again = [(); 3].map(|()| (c.redo(), c.ed.text(), c.version));
    assert_eq!(again[1..], [(true, all.to_string(), 12), (false, all.to_string(), 12)]);
    // Backspaces in a row are one step, a move between them makes two; Enter ends a run of
    // typing as a space does; a paste is a step of its own.
    [Backspace, Backspace, Left, Backspace].into_iter().for_each(|k| _ = c.key(k, false));
    assert_eq!(c.ed.text(), "state yb = 1;\nlabel x;");
    let back = [(); 2].map(|()| (c.undo(), c.ed.text()).1);
    assert_eq!(back, ["state yab = 1;\nlabel x;", all]);
    c.ed.set_caret(1, 8);
    c.insert("q");
    c.key(Enter, false);
    c.insert("r");
    c.insert("pasted text");
    let back = [(); 3].map(|()| (c.undo(), c.ed.text()).1);
    assert_eq!(back, [[all, "q\nr"].concat(), [all, "q\n"].concat(), all.to_string()]);
    // A cut removes what is selected (nothing: no edit) and can be undone; the frame's own
    // text, set anew, has nothing to undo, but the same text keeps what there was.
    c.ed.set_caret(1, 0);
    c.key(End, true);
    let v = c.version;
    let cut = (c.selected().to_string(), c.cut(), c.ed.text(), c.cut());
    assert_eq!(cut, ("label x;".to_string(), true, "state yab c = 1;\n".to_string(), false));
    assert_eq!((c.version, c.undo(), c.ed.text().as_str()), (v + 1, true, all));
    c.key(End, false);
    c.insert("!");
    c.set_text(&[all, "!"].concat(), 40);
    assert!(c.undo() && c.ed.text() == all && c.version == 41);
    c.set_text("other", 50);
    assert!(!c.undo() && !c.redo() && c.version == 50);
    // A press puts the caret down with nothing selected; a drag selects from there, and says
    // whether the caret moved.
    let mut c = Code::new("state x = 1;\nlabel x;", 0);
    frame(&mut t, DUSK, rect, REST, |ui| c.draw(ui, WidgetId(4), rect, false, false));
    let at = |col: f32, line: f32| (16.0 + 8.0 * col, 16.0 + 17.0 * line);
    c.select_all();
    c.click(at(6.0, 0.5).0, at(6.0, 0.5).1);
    assert_eq!((c.selected(), c.ed.caret()), ("", (0, 6)));
    let moved = [at(3.0, 1.5), at(3.2, 1.4)].map(|(x, y)| c.drag(x, y));
    assert_eq!((moved, c.selected()), ([true, false], "x = 1;\nlab"));
    // Drawn where it has the keyboard: under the text and on device pixels, the first line
    // from the x on and a cell more for its end, the second up to the caret.
    let draw = |c: &mut Code, t: &mut TextSystem, focus| {
        frame(t, DUSK, rect, state(None, None, true), |ui| {
            c.draw(ui, WidgetId(4), rect, false, focus)
        })
        .1
    };
    let list = draw(&mut c, &mut t, true);
    let bands: Vec<_> = find(&list, 0.0, Some(DUSK.selection)).iter().map(|i| i.rect).collect();
    assert_eq!(bands, [[64.0, 16.0, 56.0, 17.0], [16.0, 33.0, 24.0, 17.0]]);
    let first = |f: &dyn Fn(&Instance) -> bool| list.instances().iter().position(f);
    assert!(first(&|i| i.color == DUSK.selection) < first(&|i| i.kind == 4.0), "under the glyphs");
    assert!(find(&draw(&mut c, &mut t, false), 0.0, Some(DUSK.selection)).is_empty());
    // On any screen the bands are on device pixels, and meet from row to row.
    let (mut c, odd) = (Code::new("a\n\nbc", 0), RectF::new(10.3, 20.7, 300.0, 120.0));
    c.select_all();
    t.set_dpr(1.5);
    let st = state(None, None, true);
    let list = frame(&mut t, DUSK, odd, st, |ui| c.draw(ui, WidgetId(4), odd, true, true)).1;
    t.set_dpr(1.0);
    let bands: Vec<_> = find(&list, 0.0, Some(DUSK.selection)).iter().map(|i| i.rect).collect();
    let on_grid = |v: f32| ((v * 1.5).round() - v * 1.5).abs() < 1e-3;
    let edges = |b: &[f32; 4]| [b[0], b[1], b[0] + b[2], b[1] + b[3]];
    assert!(bands.len() == 3 && bands.iter().all(|b| edges(b).into_iter().all(on_grid)));
    assert!(bands.windows(2).all(|w| (w[0][1] + w[0][3] - w[1][1]).abs() < 1e-3), "{bands:?}");
    // The wheel takes the caret along with the view, and then nothing is selected.
    let mut c = Code::new(&"line\n".repeat(50), 0);
    frame(&mut t, DUSK, rect, REST, |ui| c.draw(ui, WidgetId(4), rect, false, false));
    c.key(Down, true);
    assert!(c.selected() == "line\n" && c.wheel(1000.0) && c.selected().is_empty());
    // A copy and a copy of what shows are requests like any other.
    let (mut fs, mut kernel) = (vfs::Vfs::new(), kernel::Kernel::new());
    let mut cx = Cx::new(&mut fs, &mut kernel, 0.0);
    cx.copy("x = 1;");
    cx.copy_shown();
    assert_eq!(cx.take_requests(), [Request::Copy("x = 1;".into()), Request::CopyShown]);
}

#[test]
fn a_screens_cells_are_selected_drawn_so_and_read_as_text() {
    use screen::{cell_at, draw, text};
    // Six cells by three rows: `ls -la`, a wide char (its second cell the rest of it) and an
    // x, a blank row.
    let mut cells = Vec::new();
    let mut put = |ch: char, width: u32| {
        cells.extend((ch as u32 | width << 24).to_le_bytes());
        cells.extend([0; 9]);
    };
    "ls -la".chars().for_each(|c| put(c, 1));
    let second = [('\u{597d}', 2), ('\0', 0), (' ', 1), ('x', 1), (' ', 1), (' ', 1)];
    second.into_iter().for_each(|(c, w)| put(c, w));
    (0..6).for_each(|_| put(' ', 1));
    // A point is the edge between cells nearest it, in the row under it; outside, the nearest.
    let at = |col: f32, row: f32| cell_at((6, 3), 14.0 + 8.0 * col, 14.0 + 17.0 * row);
    let edges = [at(2.4, 0.5), at(2.6, 0.5), at(9.0, 1.9), at(-3.0, -1.0), at(0.0, 7.0)];
    assert_eq!(edges, [(0, 2), (0, 3), (1, 6), (0, 0), (2, 0)]);
    assert_eq!(cell_at((6, 3), f32::NAN, f32::NAN), (0, 0));
    // The cells between two edges in reading order, either way round: each row's characters,
    // a wide one once, the blanks at a row's end left out, a line break between rows.
    assert_eq!(text(6, &cells, [(0, 3), (1, 4)]), "-la\n\u{597d} x");
    assert_eq!(text(6, &cells, [(1, 4), (0, 3)]), "-la\n\u{597d} x");
    assert_eq!(text(6, &cells, [(1, 1), (2, 6)]), " x\n");
    assert_eq!(text(6, &cells, [(0, 0), (2, 6)]), "ls -la\n\u{597d} x\n");
    assert_eq!(
        (text(6, &cells, [(1, 2), (1, 2)]), text(6, &cells, [(9, 0), (9, 9)])),
        ("".into(), "".into())
    );
    // Drawn in the theme's selection, under the characters: a band a row.
    let (mut t, mut list, r) = (ts(), DrawList::new(), RectF::new(0.0, 0.0, 200.0, 100.0));
    draw(&mut list, &mut t, DUSK, r, (6, 3, None, &cells), (true, Some([(1, 4), (0, 3)])));
    let bands: Vec<_> = find(&list, 0.0, Some(DUSK.selection)).iter().map(|i| i.rect).collect();
    assert_eq!(bands, [[38.0, 14.0, 24.0, 17.0], [14.0, 31.0, 32.0, 17.0]]);
    let glyph = list.instances().iter().position(|i| i.kind == 4.0);
    assert!(list.instances().iter().position(|i| i.color == DUSK.selection) < glyph);
    let mut none = DrawList::new();
    draw(&mut none, &mut t, DUSK, r, (6, 3, None, &cells), (true, Some([(1, 4), (1, 4)])));
    assert!(find(&none, 0.0, Some(DUSK.selection)).is_empty() && none.len() + 2 == list.len());
    // On any screen the bands are on device pixels, and meet from row to row.
    let (mut list, odd) = (DrawList::new(), RectF::new(0.3, 0.7, 200.0, 100.0));
    t.set_dpr(1.25);
    draw(&mut list, &mut t, DUSK, odd, (6, 3, None, &cells), (true, Some([(0, 1), (2, 5)])));
    let bands: Vec<_> = find(&list, 0.0, Some(DUSK.selection)).iter().map(|i| i.rect).collect();
    let on_grid = |v: f32| ((v * 1.25).round() - v * 1.25).abs() < 1e-3;
    let edges = |b: &[f32; 4]| [b[0], b[1], b[0] + b[2], b[1] + b[3]];
    assert!(bands.len() == 3 && bands.iter().all(|b| edges(b).into_iter().all(on_grid)));
    assert!(bands.windows(2).all(|w| (w[0][1] + w[0][3] - w[1][1]).abs() < 1e-3), "{bands:?}");
}

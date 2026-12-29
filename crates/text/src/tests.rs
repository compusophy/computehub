use super::*;
use gfx::{DrawList, Instance, Rgba};
use std::sync::atomic::{AtomicUsize, Ordering};

const SANS: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../../../assets/fonts/deferred/Inter-SemiBold.ttf");
const MONO: &[u8] = include_bytes!("../../../assets/fonts/deferred/JetBrainsMono-Regular.ttf");
const SYM_A: &[u8] = include_bytes!("../../../assets/fonts/lazy/symbols-a.ttf");
const SYM_B: &[u8] = include_bytes!("../../../assets/fonts/lazy/symbols-b.ttf");

const WHITE: Rgba = Rgba::hex(0xffffff);
const SANS14: TextStyle = TextStyle::new(FontId::Sans, 14.0, WHITE);
const BOLD20: TextStyle = TextStyle::new(FontId::SansBold, 20.0, WHITE);
const MONO13: TextStyle = TextStyle::new(FontId::Mono, 13.0, WHITE);

fn ts() -> TextSystem {
    let mut t = TextSystem::new(SANS.to_vec()).unwrap();
    t.set_font(FontId::SansBold, BOLD.to_vec()).unwrap();
    t.set_font(FontId::Mono, MONO.to_vec()).unwrap();
    t
}

fn sans(size: f32) -> TextStyle {
    TextStyle::new(FontId::Sans, size, WHITE)
}

fn glyphs(list: &DrawList) -> Vec<Instance> {
    list.instances().iter().filter(|i| i.kind == 4.0).copied().collect()
}

fn on_grid(v: f32, dpr: f32) -> bool {
    (v * dpr - (v * dpr).round()).abs() < 1e-3
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn metrics_and_glyphs_land_on_device_pixels() {
    let mut t = ts();
    // Inter: (1984 + 494) / 2048 * 14 = 16.94; Mono: 1.32 * 13 = 17.16.
    assert_eq!((t.line_height(SANS14), t.line_height(MONO13)), (17.0, 17.0));
    assert_eq!((t.ascent(MONO13), t.descent(MONO13)), (13.0, 4.0));
    for dpr in [1.25, 1.5, 2.0, 3.0] {
        t.set_dpr(dpr);
        for style in [SANS14, MONO13, BOLD20] {
            for v in [t.line_height(style), t.ascent(style), t.descent(style)] {
                assert!(on_grid(v, dpr), "{v} at {dpr}");
            }
        }
        assert!(on_grid(t.cell_width(13.0), dpr) && on_grid(t.snap(0.37), dpr));
    }
    t.set_dpr(1.0);
    assert_eq!([13.0, 12.0, 0.0].map(|s| t.cell_width(s)), [8.0, 7.0, 0.0]); // 7.8 and 7.2
    for (dpr, want) in [(f32::NAN, 1.0), (-1.0, 1.0), (0.0, 1.0), (100.0, 8.0)] {
        t.set_dpr(dpr);
        assert_eq!(t.dpr(), want);
    }
    assert_eq!((t.line_height(sans(0.0)), t.line_height(sans(0.01))), (0.0, 1.0 / 8.0));
    for dpr in [1.0, 1.5, 2.0, 2.625] {
        let (mut t, mut list) = (ts(), DrawList::new());
        t.set_dpr(dpr);
        t.draw_text(&mut list, 10.3, 20.7, "Snap gj", SANS14);
        t.draw_text(&mut list, 3.1, 40.45, "mono{}", MONO13);
        let g = glyphs(&list);
        assert_eq!(g.len(), 12);
        for i in &g {
            let ([x, y, w, h], [u, v, uw, vh]) = (i.rect, i.uv);
            assert!(on_grid(x, dpr) && on_grid(y, dpr), "{:?} at {dpr}", i.rect);
            // Sampled 1:1: the rect is the uv size in device pixels.
            assert!((w * dpr - uw).abs() < 1e-3 && (h * dpr - vh).abs() < 1e-3);
            assert!(u >= 1.0 && v >= 1.0 && u + uw < 1024.0 && v + vh < 1024.0);
        }
    }
    // Twice the dpr is a separate cache entry; the same glyph and size, one slot.
    let (mut t, mut list) = (ts(), DrawList::new());
    t.draw_text(&mut list, 0.0, 20.0, "O", SANS14);
    t.set_dpr(2.0);
    t.draw_text(&mut list, 0.0, 20.0, "OO", SANS14);
    let g = glyphs(&list);
    assert!((g[1].uv[2] - 2.0 * g[0].uv[2]).abs() <= 2.0 && g[0].uv != g[1].uv);
    assert!(g[2].uv == g[1].uv);
    assert_eq!(t.atlas_mut().size(), (ATLAS_SIZE, ATLAS_SIZE));
}

#[test]
fn atlas_cells_and_fallbacks() {
    let (mut t, mut list, mut resets) = (ts(), DrawList::new(), 0);
    // Big glyphs at many sizes: far more than 1024 x 1024 holds. In no frame, the atlas is
    // cleared whenever it is full, and the glyph that found it so is placed at once.
    for size in (100..=400).step_by(5) {
        let style = TextStyle::new(FontId::SansBold, size as f32, WHITE);
        let (cleared, drawn) = (t.atlas_generation(), list.len());
        t.draw_text(&mut list, 0.0, 400.0, "MWQ@", style);
        resets += t.atlas_generation() - cleared;
        assert_eq!(list.len(), drawn + 4, "at {size}");
    }
    assert!(resets >= 1 && resets == t.atlas_mut().generation(), "{resets} resets");
    // After a reset, new glyphs get fresh, in-bounds slots.
    list.clear();
    t.draw_text(&mut list, 0.0, 40.0, "fresh", SANS14);
    assert!(glyphs(&list).iter().all(|g| g.uv[0] + g.uv[2] < 1024.0 && g.uv[1] + g.uv[3] < 1024.0));
    // A glyph wider than the atlas (U+23E5 is 1.26 em) is skipped without a
    // reset, and so is any glyph over 1000 device px per em.
    t.add_fallback(SYM_B.to_vec()).unwrap();
    list.clear();
    t.draw_text(&mut list, 0.0, 900.0, "\u{23e5}", sans(900.0));
    t.set_dpr(2.0);
    t.draw_text(&mut list, 0.0, 900.0, "i", sans(501.0));
    assert!(list.is_empty() && t.atlas_generation() == resets);
    t.draw_text(&mut list, 0.0, 900.0, "\u{23e5}i", sans(400.0));
    assert_eq!(list.len(), 2);
    let (mut t, mut list) = (ts(), DrawList::new());
    // No face has U+273B yet: a hollow box in a cell, .notdef in a line.
    t.draw_cell_char(&mut list, 0.0, 13.0, 8.0, '✻', 13.0, WHITE);
    assert!(list.instances()[0].kind == 1.0 && t.measure("✻", MONO13) > 0.0);
    t.add_fallback(SYM_A.to_vec()).unwrap();
    t.add_fallback(SYM_B.to_vec()).unwrap();
    // Symbols A has U+273B (750 units, wider than a cell), only Symbols B U+23BF;
    // the built-ins stand in for each other: Inter lacks box drawing, Mono a check.
    assert!(near(t.measure("✻", MONO13), 750.0 * 13.0 / 1000.0));
    assert!(near(t.measure("✻", SANS14), 750.0 * 14.0 / 1000.0));
    assert!(near(t.measure("⎿", MONO13), 699.0 * 13.0 / 1000.0));
    assert!(near(t.measure("─", SANS14), 600.0 * 14.0 / 1000.0));
    assert!(near(t.measure("✓", MONO13), 1811.0 * 13.0 / 2048.0));
    for c in ['✻', '⎿', '⠋', '⣿'] {
        list.clear();
        t.draw_cell_char(&mut list, 16.0, 13.0, 8.0, c, 13.0, WHITE);
        let g = glyphs(&list);
        // Scaled to the cell: its width, within the ink's overhang.
        let [x, _, w, _] = g[0].rect;
        assert!(g.len() == 1 && w <= 9.0 && x >= 15.0 && x + w <= 26.0, "{c} {g:?}");
    }
    // Braille frames scale together: a full cell and a top row share a top edge.
    list.clear();
    t.draw_cell_char(&mut list, 0.0, 13.0, 8.0, '⣿', 13.0, WHITE);
    t.draw_cell_char(&mut list, 8.0, 13.0, 8.0, '⠉', 13.0, WHITE);
    let g = glyphs(&list);
    assert!((g[0].rect[1] - g[1].rect[1]).abs() <= 1.0, "{g:?}");
    // Bad fonts are refused, naming the slot; fallbacks are capped.
    let e = TextSystem::new(vec![1, 2, 3]).err().unwrap();
    let e2 = t.set_font(FontId::SansBold, vec![1]).unwrap_err();
    assert!(e.starts_with("sans:") && e2.starts_with("sans bold:"));
    assert!(t.has_font(FontId::SansBold) && t.add_fallback(vec![0; 10]).is_err());
    while t.fallback_count() < MAX_FALLBACKS {
        t.add_fallback(SYM_B.to_vec()).unwrap();
    }
    assert!(t.add_fallback(SYM_B.to_vec()).is_err());
    list.clear();
    let (size, cw, row, lh) = (13.0, t.cell_width(13.0), 40.0, t.line_height(MONO13));
    let base = row + t.ascent(MONO13);
    for (i, c) in "─│█╭".chars().enumerate() {
        t.draw_cell_char(&mut list, i as f32 * cw, base, cw, c, size, WHITE);
    }
    let g = glyphs(&list);
    assert_eq!(g.len(), 4);
    // ─ and █ reach both cell edges; │ and █ reach both row edges.
    for (x0, [x, _, w, _]) in [(0.0, g[0].rect), (2.0 * cw, g[2].rect)] {
        assert!(x <= x0 && x + w >= x0 + cw, "{x} {w}");
    }
    for [_, y, _, h] in [g[1].rect, g[2].rect] {
        assert!(y <= row && y + h >= row + lh, "{y} {h}");
    }
    // The block's texels are opaque right at the cell's edges.
    let ([ux, uy, uw, uh], dx) = (g[2].uv, g[2].rect[0]);
    let px = t.atlas_mut().pixels();
    let at = |x: f32| px[(uy + (uh / 2.0).floor()) as usize * 1024 + x as usize];
    let first = ux + (2.0 * cw - dx).round();
    let last = ux + (3.0 * cw - dx).round() - 1.0;
    assert!(first >= ux && last < ux + uw);
    assert_eq!((at(first), at(last)), (255, 255));
    // Plain Mono glyphs keep their size and sit centered.
    list.clear();
    t.draw_cell_char(&mut list, 80.0, base, cw, 'A', size, WHITE);
    t.draw_text(&mut list, 80.0, base, "A", MONO13);
    let g = glyphs(&list);
    assert!(g[0].uv[2..] == g[1].uv[2..] && (g[0].rect[0] - g[1].rect[0]).abs() <= 1.0);
    // Spaces, control chars and bad sizes draw nothing.
    list.clear();
    for c in [' ', '\n', '\u{1b}'] {
        t.draw_cell_char(&mut list, 0.0, base, cw, c, size, WHITE);
    }
    t.draw_cell_char(&mut list, 0.0, base, cw, 'A', f32::NAN, WHITE);
    t.draw_cell_char(&mut list, 0.0, base, 0.0, 'A', size, WHITE);
    assert!(list.is_empty());
}

static SQUARES: AtomicUsize = AtomicUsize::new(0);

/// The middle 80% of the box, counting its rasterizations.
fn square(o: &mut Vec<Vec<Point>>) {
    SQUARES.fetch_add(1, Ordering::Relaxed);
    let p = |x, y| Point { x, y, on: true };
    o.push(vec![p(100.0, 100.0), p(900.0, 100.0), p(900.0, 900.0), p(100.0, 900.0)]);
}

static SEEDS: AtomicUsize = AtomicUsize::new(0);

/// A square `seed` px wide from the box's corner, counting its rasterizations.
fn seeded(seed: u32, o: &mut Vec<Vec<Point>>) {
    SEEDS.fetch_add(1, Ordering::Relaxed);
    let (p, s) = (|x, y| Point { x, y, on: true }, seed as f32);
    o.push(vec![p(0.0, 0.0), p(s, 0.0), p(s, s), p(0.0, s)]);
}

#[test]
fn vectors_are_cached_and_drawn_on_device_pixels() {
    let (mut t, mut list) = (ts(), DrawList::new());
    t.set_dpr(2.0);
    // A 25 x 25 square centered in r: 50 device px from (36, 40), so the shape is 40 px from (41, 45).
    let r = RectF::new(10.3, 20.1, 40.0, 25.0);
    t.draw_vector(&mut list, r, 7, square, WHITE);
    t.atlas_mut().take_dirty();
    t.draw_vector(&mut list, r, 7, square, WHITE);
    let g = glyphs(&list);
    assert!(
        g[0] == g[1]
            && SQUARES.load(Ordering::Relaxed) == 1
            && t.atlas_mut().take_dirty().is_none()
    );
    let ([x, y, w, h], [u, v, ..]) = (g[0].rect, g[0].uv);
    assert!(
        on_grid(x, 2.0)
            && on_grid(y, 2.0)
            && (x * 2.0 - 41.0).abs() <= 1.0
            && (y * 2.0 - 45.0).abs() <= 1.0
    );
    assert!((w * 2.0 - 40.0).abs() <= 1.0 && (h * 2.0 - 40.0).abs() <= 1.0, "{:?}", g[0].rect);
    let px = t.atlas_mut().pixels();
    assert_eq!(px[(v + 20.0) as usize * 1024 + (u + 20.0) as usize], 255);
    // Too small or too big draws nothing; two shapes too big to share the atlas clear it.
    t.draw_vector(&mut list, RectF::new(0.0, 0.0, 0.2, 9.0), 7, square, WHITE);
    t.draw_vector(&mut list, RectF::new(0.0, 0.0, 600.0, 600.0), 7, square, WHITE);
    assert!(list.len() == 2 && t.atlas_generation() == 0);
    t.draw_vector(&mut list, RectF::new(0.0, 0.0, 450.0, 450.0), 8, square, WHITE);
    t.draw_vector(&mut list, RectF::new(0.0, 0.0, 450.0, 450.0), 9, square, WHITE);
    assert!(t.atlas_generation() == 1 && SQUARES.load(Ordering::Relaxed) == 3);
    // The cleared atlas lost the small one: it comes back in a fresh slot.
    t.draw_vector(&mut list, r, 7, square, WHITE);
    assert_eq!((list.len(), SQUARES.load(Ordering::Relaxed)), (5, 4));
    // Seeded shapes are cached by seed, apart from the ids: seed 7 is not shape 7.
    list.clear();
    for seed in [7, 7, 500, 7] {
        t.draw_seeded(&mut list, r, seed, seeded, WHITE);
    }
    let w: Vec<f32> = glyphs(&list).iter().map(|g| g.rect[2] * 2.0).collect();
    assert_eq!((w, SEEDS.load(Ordering::Relaxed)), (vec![1.0, 1.0, 25.0, 1.0], 2));
    // Hashed shapes (a made icon's) are cached by hash, apart from both: hash 7 is a third.
    let (made, p) = (std::cell::Cell::new(0), |x, y| Point { x, y, on: true });
    let half = |o: &mut Vec<Vec<Point>>| {
        made.set(made.get() + 1);
        o.push(vec![p(0.0, 0.0), p(500.0, 0.0), p(500.0, 500.0), p(0.0, 500.0)]);
    };
    list.clear();
    for hash in [7, 7, 8, 7] {
        t.draw_hashed(&mut list, r, hash, &half, WHITE);
    }
    let g = glyphs(&list);
    let w: Vec<f32> = g.iter().map(|g| g.rect[2] * 2.0).collect();
    assert_eq!((w, made.get()), (vec![25.0; 4], 2));
    assert!(g.iter().all(|g| on_grid(g.rect[0], 2.0) && on_grid(g.rect[1], 2.0)));
}

/// The whole box, solid; and its outer tenth all round, a ring whose middle is empty.
fn block(o: &mut Vec<Vec<Point>>) {
    let p = |x, y| Point { x, y, on: true };
    o.push(vec![p(0.0, 0.0), p(1000.0, 0.0), p(1000.0, 1000.0), p(0.0, 1000.0)]);
}
fn ring(o: &mut Vec<Vec<Point>>) {
    let p = |x, y| Point { x, y, on: true };
    block(o);
    o.push(vec![p(100.0, 100.0), p(100.0, 900.0), p(900.0, 900.0), p(900.0, 100.0)]);
}

/// A frame as a shell draws one: `draw` in passes until the atlas was not cleared under one,
/// two at most. How many it took.
fn frame(
    t: &mut TextSystem,
    list: &mut DrawList,
    draw: &dyn Fn(&mut TextSystem, &mut DrawList),
) -> usize {
    t.begin_frame();
    let mut passes = 0;
    for _ in 0..2 {
        let cleared = t.pass();
        list.clear();
        draw(t, list);
        passes += 1;
        if t.atlas_generation() == cleared {
            break;
        }
    }
    t.end_frame();
    passes
}

#[test]
fn a_frame_clears_the_atlas_once_and_draws_no_glyph_from_anothers_pixels() {
    let (mut t, mut list) = (ts(), DrawList::new());
    t.set_dpr(2.0);
    let (r, grey) = (RectF::new(0.0, 0.0, 450.0, 450.0), Rgba(1, 1, 1, 255));
    // Each glyph of the list by its color, with the atlas as it is now under its middle and
    // under its left edge: 255 and 255 for the block, 0 and 255 for the ring.
    let seen = |t: &mut TextSystem, list: &DrawList| -> Vec<(Rgba, u8, u8)> {
        let px = t.atlas_mut().pixels();
        let at = |x: f32, y: f32| px[y as usize * 1024 + x as usize];
        let one = |g: &Instance| {
            let [u, v, w, h] = g.uv;
            (g.color, at(u + w / 2.0, v + h / 2.0), at(u + w / 20.0, v + h / 2.0))
        };
        glyphs(list).iter().map(one).collect()
    };
    // Two shapes 900 px a side cannot share the atlas. The frame that meets the second clears
    // the atlas once and is drawn again into it, empty, in its own order: the block has its
    // place, the ring none, and is left out (it was placed at once, over the block's pixels,
    // which the block went on to be drawn from). Every frame the same, at one clear each.
    let both = |t: &mut TextSystem, list: &mut DrawList| {
        t.draw_text(list, 0.0, 40.0, "ab", SANS14);
        t.draw_vector(list, r, 8, block, WHITE);
        t.draw_vector(list, r, 9, ring, grey);
        t.draw_text(list, 0.0, 80.0, "c", SANS14);
    };
    for n in 1..=3 {
        assert_eq!((frame(&mut t, &mut list, &both), t.atlas_generation()), (2, n), "frame {n}");
        let shown = seen(&mut t, &list);
        assert_eq!((shown.len(), shown[2]), (4, (WHITE, 255, 255)), "frame {n}: a, b, block, c");
    }
    // The block gone, the ring has room once the atlas is cleared for it: the frame it comes
    // in, since what found no room is not remembered as a glyph that draws nothing.
    let ring_only = |t: &mut TextSystem, list: &mut DrawList| t.draw_vector(list, r, 9, ring, grey);
    assert_eq!((frame(&mut t, &mut list, &ring_only), t.atlas_generation()), (2, 4));
    assert_eq!(seen(&mut t, &list), [(grey, 0, 255)]);
    assert_eq!((frame(&mut t, &mut list, &ring_only), t.atlas_generation()), (1, 4), "and stays");
    // Between the clear and the next pass the atlas takes nothing: what is asked for then is
    // left out of a pass that is drawn again anyway, and the next pass has an empty atlas.
    t.begin_frame();
    let (cleared, n) = (t.pass(), list.len());
    t.draw_vector(&mut list, r, 8, block, WHITE);
    t.draw_text(&mut list, 0.0, 40.0, "ab", SANS14);
    assert_eq!((list.len(), t.atlas_generation()), (n, cleared + 1));
    // A pass inside the pass (a desktop in a window draws in a loop of its own) draws again
    // for that clear, and the outer pass still sees it: the count is not taken by reading it.
    t.begin_frame();
    let inner = t.pass();
    t.draw_vector(&mut list, r, 8, block, WHITE);
    assert_eq!((list.len(), t.atlas_generation()), (n + 1, inner));
    t.end_frame();
    assert!(t.atlas_generation() != cleared, "the outer pass is to be drawn again");
    // In the frame its clear is spent: the ring is left out, in this pass and the next.
    let left_out = [0; 2].map(|_| {
        let cleared = t.pass();
        t.draw_vector(&mut list, r, 9, ring, grey);
        (list.len(), t.atlas_generation() == cleared)
    });
    assert_eq!(left_out, [(n + 1, true); 2]);
    t.end_frame();
    // Ending more frames than began is nothing; in no frame the atlas is cleared as before.
    t.end_frame();
    t.draw_vector(&mut list, r, 9, ring, grey);
    assert_eq!((list.len(), t.atlas_generation()), (n + 2, cleared + 2));
    assert_eq!(seen(&mut t, &list).last(), Some(&(grey, 0, 255)));
}

#[test]
fn empty_slots_until_the_deferred_fonts_arrive() {
    let mut t = TextSystem::new(SANS.to_vec()).unwrap();
    assert!(t.has_font(FontId::Sans) && !t.has_font(FontId::SansBold) && !t.has_font(FontId::Mono));
    // SansBold is Sans: same metrics, same glyphs.
    let (mut a, mut b) = (DrawList::new(), DrawList::new());
    let bold = t.draw_text(&mut a, 0.0, 30.0, "Hello", BOLD20);
    assert_eq!(bold, t.draw_text(&mut b, 0.0, 30.0, "Hello", sans(20.0)));
    assert_eq!((glyphs(&a).len(), a.instances()), (5, b.instances()));
    assert_eq!(t.line_height(BOLD20), t.line_height(sans(20.0)));
    // Mono draws nothing but keeps JetBrains Mono's grid: 0.6 em a char.
    let w = t.measure("abc\t", MONO13);
    let cells = [10.0, 13.0, 12.0].map(|s| t.cell_width(s));
    assert!(near(w, 7.0 * 0.6 * 13.0) && cells == [6.0, 8.0, 7.0]);
    let v = |t: &TextSystem| [t.line_height(MONO13), t.ascent(MONO13), t.descent(MONO13)];
    let (vm, list) = (v(&t), &mut DrawList::new());
    assert_eq!(t.draw_text(list, 0.0, 13.0, "abc\t", MONO13), w);
    for c in ['A', '─', '✻'] {
        t.draw_cell_char(list, 0.0, 13.0, 8.0, c, 13.0, WHITE);
    }
    assert!(list.is_empty() && t.measure("─", SANS14) == t.measure("\u{ffff}", SANS14));
    // Filling the slots changes glyphs but not the grid.
    t.set_font(FontId::Mono, MONO.to_vec()).unwrap();
    t.set_font(FontId::SansBold, BOLD.to_vec()).unwrap();
    assert!(t.has_font(FontId::SansBold) && t.has_font(FontId::Mono));
    assert_eq!((t.measure("abc\t", MONO13), v(&t)), (w, vm));
    assert_eq!([10.0, 13.0, 12.0].map(|s| t.cell_width(s)), cells);
    assert!(near(t.measure("─", SANS14), 0.6 * 14.0) && t.measure("Hello", BOLD20) > bold);
    t.draw_cell_char(list, 0.0, 13.0, 8.0, 'A', 13.0, WHITE);
    assert_eq!(glyphs(list).len(), 1);
    // Replacing a slot drops its cached glyphs: SemiBold as Sans has the
    // same glyph ids as Regular, yet draws fresh, as SansBold does.
    let old = t.draw_text(&mut a, 0.0, 30.0, "O", sans(20.0));
    t.set_font(FontId::Sans, BOLD.to_vec()).unwrap();
    assert!(t.draw_text(&mut a, 0.0, 30.0, "O", sans(20.0)) > old);
    t.draw_text(&mut a, 0.0, 30.0, "O", BOLD20);
    let g = glyphs(&a);
    let [r, s, bo] = [&g[g.len() - 3], &g[g.len() - 2], &g[g.len() - 1]];
    assert!(r.uv != s.uv && s.rect[2..] == bo.rect[2..]);
}

#[test]
fn measures_draws_and_wraps() {
    let mut t = ts();
    // Inter 'A' advances 1413 of 2048 units; JetBrains Mono is 600 of 1000.
    assert!(near(t.measure("A", SANS14), 1413.0 * 14.0 / 2048.0));
    assert!(near(t.measure("iiii", MONO13), 4.0 * 7.8));
    assert_eq!(t.measure("iiii", MONO13), t.measure("WWWW", MONO13));
    assert!(t.measure("WWW", SANS14) > t.measure("iii", SANS14));
    assert_eq!((t.measure("", SANS14), t.measure("abc", sans(f32::NAN))), (0.0, 0.0));
    assert_eq!(t.measure("a\tb", MONO13), t.measure("a    b", MONO13));
    assert_eq!(t.measure("a\u{7}b", MONO13), t.measure("ab", MONO13));
    let mut list = DrawList::new();
    let adv = t.draw_text(&mut list, 10.0, 30.0, "Hello, world", SANS14);
    assert_eq!(adv, t.measure("Hello, world", SANS14));
    assert_eq!(t.draw_text(&mut list, 0.0, 0.0, "abc", sans(0.0)), 0.0);
    // All but the space, left to right, on the baseline: 'H' is cap height tall.
    let g = glyphs(&list);
    assert_eq!((g.len(), list.len()), (11, 11));
    assert!(g.windows(2).all(|w| w[0].rect[0] < w[1].rect[0]));
    let h = g[0].rect;
    assert!((h[1] + h[3] - 30.0).abs() <= 1.0 && h[1] < 21.0, "{h:?}");
    assert!(t.atlas_generation() == 0 && t.atlas_mut().take_dirty().is_some());
    let w = t.measure("hello world", SANS14);
    assert_eq!(t.wrap("hello world", SANS14, w), ["hello world"]);
    assert_eq!(t.wrap("hello world", SANS14, w - 1.0), ["hello", "world"]);
    assert_eq!(t.wrap("hello   world", SANS14, w - 1.0), ["hello", "world"]);
    assert_eq!(t.wrap("a\nb\r\n\nc", SANS14, 500.0), ["a", "b", "", "c"]);
    assert_eq!(t.wrap("", SANS14, 500.0), [""]);
    assert_eq!(t.wrap("  indented", MONO13, 500.0), ["  indented"]);
    // Mono: 7.8 px a char, so 5 chars fit in 40 px.
    let words = ["abcde", "fghij", "kl"];
    assert_eq!(t.wrap("abcdefghijkl", MONO13, 40.0), words);
    assert_eq!(t.wrap("ab abcdefghijkl", MONO13, 40.0)[1..], words);
    assert_eq!(t.wrap("abc", MONO13, 0.0), ["a", "b", "c"]);
    assert_eq!(t.wrap("é ü", MONO13, 500.0), ["é ü"]);
    assert_eq!(t.wrap("éééééééé", MONO13, 40.0), ["ééééé", "ééé"]);
    assert_eq!(t.ellipsize("ééééééééé", MONO13, 40.0), "éééé\u{2026}");
    // Leading spaces before a long word leave no empty first line.
    assert_eq!(t.wrap("  verylongword", MONO13, 47.0), ["verylo", "ngword"]);
    // `+`, `/` and `-` between letters or digits are break opportunities, kept at
    // the end of the line; not between two digits, nor after a leading or doubled one.
    assert_eq!(t.wrap("Alt+Shift+Enter", MONO13, 94.0), ["Alt+Shift+", "Enter"]);
    assert_eq!(t.wrap("Alt+Shift+Enter", MONO13, 63.0), ["Alt+", "Shift+", "Enter"]);
    assert_eq!(t.wrap("Alt+Shift+1-4", MONO13, 94.0), ["Alt+Shift+", "1-4"]);
    assert_eq!(t.wrap("usr/local-bin", MONO13, 79.0), ["usr/local-", "bin"]);
    assert_eq!(t.wrap("ab --cdefgh", MONO13, 63.0), ["ab", "--cdefgh"]);
    // Past ASCII is a letter (no Unicode tables): a break after `-` between `é` and `x`.
    assert_eq!(t.wrap("café-xyzw", MONO13, 47.0), ["café-", "xyzw"]);
    let w = t.measure("Shift+", SANS14);
    assert_eq!(t.wrap("Alt+Shift+Enter", SANS14, w), ["Alt+", "Shift+", "Enter"]);
    let long = "The quick brown fox jumps over the lazy dog. ".repeat(8);
    let lines = t.wrap(&long, SANS14, 180.0);
    assert!(lines.len() > 5);
    for l in &lines {
        assert!(t.measure(l, SANS14) <= 180.0 && !l.starts_with(' ') && !l.ends_with(' '), "{l:?}");
    }
    let rejoined: Vec<&str> = lines.iter().flat_map(|l| l.split_whitespace()).collect();
    assert_eq!(long.split_whitespace().collect::<Vec<_>>(), rejoined);
}

#[test]
fn a_recording_list_notes_text_and_never_touches_the_atlas() {
    let mut t = ts();
    t.atlas_mut().take_dirty();
    let mut list = DrawList::recording();
    // A line advances as drawn; cells a char at a time, spaces skipped, read as words (a wider
    // gap, an em or more, starts another run).
    let adv = t.draw_text(&mut list, 10.0, 30.0, "Send feedback", SANS14);
    assert_eq!(adv, t.measure("Send feedback", SANS14));
    let cell = t.cell_width(13.0);
    for (i, c) in "ls -la   x".chars().enumerate() {
        t.draw_cell_char(&mut list, 5.0 + i as f32 * cell, 60.0, cell, c, 13.0, WHITE);
    }
    t.draw_vector(&mut list, RectF::new(0.0, 0.0, 20.0, 20.0), 1, square, WHITE);
    let sem = list.sem().unwrap();
    let runs: Vec<&str> = sem.runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(runs, ["Send feedback", "ls -la", "x"]);
    assert_eq!(sem.runs[0].rect, RectF::new(10.0, 16.0, adv, 17.5));
    assert!(list.is_empty() && t.atlas_mut().take_dirty().is_none());
}

#[test]
fn editor_edits_across_lines() {
    let mut e = Editor::new("row {\n  label 1;\n}");
    assert_eq!((e.len(), e.is_empty(), Editor::default().is_empty()), (18, false, true));
    // Each edit, then caret and text: Enter keeps the indent left of the caret,
    // Backspace and Delete join lines at their ends, tabs become two spaces, \r and controls go.
    type Edit = (fn(&mut Editor), (usize, usize), &'static str);
    let edits: [Edit; 15] = [
        (|e| e.set_caret(1, 99), (1, 10), "row {\n  label 1;\n}"),
        (|e| e.newline(), (2, 2), "row {\n  label 1;\n  \n}"),
        (|e| e.insert("label 2;"), (2, 10), "row {\n  label 1;\n  label 2;\n}"),
        (|e| e.set_caret(2, 1), (2, 1), "row {\n  label 1;\n  label 2;\n}"),
        (|e| e.newline(), (3, 1), "row {\n  label 1;\n \n  label 2;\n}"),
        (|e| e.delete(true), (3, 0), "row {\n  label 1;\n \n label 2;\n}"),
        (|e| e.delete(true), (2, 1), "row {\n  label 1;\n  label 2;\n}"),
        (|e| e.set_caret(1, usize::MAX), (1, 10), "row {\n  label 1;\n  label 2;\n}"),
        (|e| e.delete(false), (1, 10), "row {\n  label 1;  label 2;\n}"),
        (|e| e.set_caret(0, 0), (0, 0), "row {\n  label 1;  label 2;\n}"),
        (|e| e.delete(true), (0, 0), "row {\n  label 1;  label 2;\n}"),
        (|e| e.insert("a\tb\r\nc\u{7}"), (1, 1), "a  b\ncrow {\n  label 1;  label 2;\n}"),
        (|e| e.insert("éü"), (1, 3), "a  b\ncéürow {\n  label 1;  label 2;\n}"),
        (|e| e.step(true), (1, 2), "a  b\ncéürow {\n  label 1;  label 2;\n}"),
        (|e| e.delete(false), (1, 2), "a  b\ncérow {\n  label 1;  label 2;\n}"),
    ];
    for (edit, caret, text) in edits {
        edit(&mut e);
        assert_eq!((e.caret(), e.text()), (caret, text.to_string()));
    }
    assert_eq!(e.line_count(), 4);
}

#[test]
fn editor_selects_and_an_edit_takes_the_selections_place() {
    let mut e = Editor::new("one two\nthree");
    assert_eq!((e.selection(), e.selected(), e.as_str()), (None, "", "one two\nthree"));
    // Shift+Right twice selects two chars from the caret; back past where it began, the other
    // way round.
    (0..2).for_each(|_| e.arrow(false, true));
    assert_eq!((e.selection(), e.selected(), e.caret()), (Some((0, 2)), "on", (0, 2)));
    e.select(false);
    e.set_caret(0, 4);
    (0..3).for_each(|_| e.arrow(true, true));
    assert_eq!((e.selected(), e.caret()), ("ne ", (0, 1)));
    // An arrow without Shift ends it at that end, no further; with none it steps.
    e.arrow(false, false);
    assert_eq!((e.selection(), e.caret()), (None, (0, 4)));
    (0..2).for_each(|_| e.arrow(false, true));
    e.arrow(true, false);
    assert_eq!((e.selection(), e.caret()), (None, (0, 4)));
    e.arrow(true, false);
    assert_eq!(e.caret(), (0, 3));
    // A move after `select(true)` takes the selection's end with it, across lines; after
    // `select(false)` nothing is selected.
    e.set_caret(0, 4);
    e.select(true);
    e.move_to_line(1);
    assert_eq!((e.selected(), e.caret()), ("two\nthre", (1, 4)));
    e.select(false);
    assert_eq!(e.selection(), None);
    // What is typed takes its place, and so does a line break; Backspace and Delete remove it
    // alone; a cut says whether there was any.
    e.set_caret(0, 4);
    e.select(true);
    e.set_caret(0, 7);
    e.insert("2");
    assert_eq!((e.text().as_str(), e.caret(), e.selection()), ("one 2\nthree", (0, 5), None));
    e.select(true);
    e.set_caret(1, 2);
    e.newline();
    assert_eq!((e.text().as_str(), e.caret()), ("one 2\nree", (1, 0)));
    for back in [true, false] {
        e.set_caret(1, 1);
        e.select(true);
        e.set_caret(1, 2);
        e.delete(back);
        assert_eq!((e.text().as_str(), e.caret()), ("one 2\nre", (1, 1)));
        e.insert("e");
    }
    e.select_all();
    assert_eq!((e.selected(), e.caret()), ("one 2\nree", (1, 3)));
    assert!(e.cut() && e.is_empty() && !e.cut() && e.selection().is_none());
    // A char goes whole, however many bytes it takes.
    let mut e = Editor::new("é√");
    e.arrow(false, true);
    assert_eq!((e.selection(), e.selected()), (Some((0, 2)), "é"));
}

#[test]
fn a_history_undoes_steps_and_runs_and_forgets_the_oldest() {
    // An editor that appends: an edit of `run` adds `add`.
    let edit = |h: &mut History<String>, s: &mut String, run: u8, add: &str| {
        h.edit(run, || (s.clone(), s.len()));
        s.push_str(add);
    };
    let undo = |h: &mut History<String>, s: &mut String| h.undo(s, s.len()).then(|| s.clone());
    let redo = |h: &mut History<String>, s: &mut String| h.redo(s, s.len()).then(|| s.clone());
    let (mut h, mut s) = (History::default(), String::new());
    assert_eq!((undo(&mut h, &mut s), redo(&mut h, &mut s)), (None, None));
    // A run is one step until it ends; another run, or an edit of its own (0), is the next.
    "hello".chars().for_each(|c| edit(&mut h, &mut s, 1, &c.to_string()));
    h.end_run();
    "wo".chars().for_each(|c| edit(&mut h, &mut s, 1, &c.to_string()));
    edit(&mut h, &mut s, 2, "<");
    edit(&mut h, &mut s, 2, "<");
    edit(&mut h, &mut s, 0, "PASTE");
    edit(&mut h, &mut s, 0, "!");
    let back: Vec<_> = (0..6).map(|_| undo(&mut h, &mut s)).collect();
    let want = ["hellowo<<PASTE", "hellowo<<", "hellowo", "hello", ""].map(|s| Some(s.to_string()));
    assert_eq!(back, [&want[..], &[None]].concat());
    // Undone, they are there to do again, in turn, until the next edit.
    let again: Vec<_> = (0..2).map(|_| redo(&mut h, &mut s)).collect();
    assert_eq!(again, [Some("hello".to_string()), Some("hellowo".to_string())]);
    edit(&mut h, &mut s, 1, "?");
    assert_eq!((redo(&mut h, &mut s), s.as_str()), (None, "hellowo?"));
    // An undo ends a run (as doing again does, even nothing): what is typed after it is a step
    // of its own.
    edit(&mut h, &mut s, 1, "a");
    edit(&mut h, &mut s, 1, "b");
    assert_eq!(undo(&mut h, &mut s).as_deref(), Some("hellowo?"));
    edit(&mut h, &mut s, 1, "c");
    assert_eq!(undo(&mut h, &mut s).as_deref(), Some("hellowo?"));
    // The oldest steps go past 100 of them, or a MiB; cleared, none is left.
    let (mut h, mut s) = (History::default(), String::new());
    (0..150).for_each(|i| edit(&mut h, &mut s, 0, &i.to_string()));
    let steps = (0..200).take_while(|_| h.undo(&mut s, 0)).count();
    assert_eq!((steps, s.starts_with("01234") && s.ends_with("4849")), (100, true));
    let (mut h, mut s) = (History::default(), "x".repeat(300 << 10));
    (0..5).for_each(|_| edit(&mut h, &mut s, 0, "y"));
    assert_eq!((0..9).take_while(|_| h.undo(&mut s, 0)).count(), 3, "three of 300 KiB in a MiB");
    edit(&mut h, &mut s, 0, "z");
    h.clear();
    assert!(!h.undo(&mut s, 0) && !h.redo(&mut s, 0));
}

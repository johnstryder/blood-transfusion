//! What the window is drawn with: colours, type, and shapes that look printed by hand.

use rune::{Color, El, Family, LineCap, Shape, TextStyle, canvas_with, row, text};

pub fn ground() -> Color {
    Color::srgb(0x090909)
}
pub fn panel() -> Color {
    Color::srgb(0x151413)
}
pub fn white() -> Color {
    Color::srgb(0xf5f3f0)
}
pub fn grey() -> Color {
    Color::srgb(0x9a9791)
}
pub fn faint() -> Color {
    Color::srgb(0x3a3836)
}
/// Areas of ink, with black on top.
pub fn blood() -> Color {
    Color::srgb(0xe3253f)
}
/// Red letters, a little lighter so they stay readable on black.
pub fn red() -> Color {
    Color::srgb(0xff4c61)
}

pub const TEXT: TextStyle = mono(14.0, 400.0, 22.0);
pub const CAPS: TextStyle = TextStyle { tracking: 0.6, ..mono(13.0, 500.0, 18.0) };
pub const NAME: TextStyle = mono(20.0, 500.0, 28.0);
/// A file's name when there is little else to say.
pub const HERO: TextStyle = mono(26.0, 500.0, 34.0);
pub const CODE: TextStyle = mono(23.0, 500.0, 32.0);

const fn mono(size: f32, weight: f32, line_height: f32) -> TextStyle {
    TextStyle { line_height, ..TextStyle::new(size, weight) }
}

/// Anton, for the name and the big number.
pub const fn poster(size: f32) -> TextStyle {
    TextStyle { family: Family::Named("Anton"), line_height: size * 1.2, ..TextStyle::new(size, 400.0) }
}

/// The same uneven number from 0 to 1 every time for `i`, so nothing jitters between frames.
fn uneven(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    (x & 0xffff) as f32 / 65535.0
}

/// A `w` by `h` block of ink whose edge wanders inwards by up to `rough`.
fn block(w: f32, h: f32, rough: f32, seed: u32) -> Vec<[f32; 2]> {
    let steps = |length: f32| (length / 5.0).ceil().max(2.0) as u32;
    let (across, down) = (steps(w), steps(h));
    let wander = |side: u32, i: u32| {
        // Long flat runs with an occasional bite read as a print, not as noise.
        let v = uneven(seed.wrapping_mul(977) + side * 7919 + i / 2 * 2 + i % 3 / 2);
        if v > 0.55 { (v - 0.55) / 0.45 * rough } else { 0.0 }
    };
    let mut p = Vec::with_capacity(2 * (across + down) as usize);
    let at = |i: u32, n: u32, length: f32| i as f32 / n as f32 * length;
    p.extend((0..across).map(|i| [at(i, across, w), wander(0, i)]));
    p.extend((0..down).map(|i| [w - wander(1, i), at(i, down, h)]));
    p.extend((0..across).map(|i| [w - at(i, across, w), h - wander(2, i)]));
    p.extend((0..down).map(|i| [wander(3, i), h - at(i, down, h)]));
    p
}

/// `El`, printed on a block of `color`.
pub fn inked(e: El, color: Color, seed: u32) -> El {
    e.shape_with(move |[w, h], _| Shape::new().fill(block(w, h, 2.2, seed), color))
}

/// Black capitals on red.
pub fn stamp(words: &str) -> El {
    let seed = words.bytes().map(u32::from).sum();
    inked(row().px(7.0).py(1.0), blood(), seed).child(text(words.to_uppercase()).font(CAPS).color(ground()))
}

/// The line under a tab: torn and red under the chosen one.
pub fn underline(chosen: bool) -> El {
    canvas_with(move |[w, h], _| {
        if !chosen {
            return Shape::new().rect([0.0, 0.0, w, 1.0], faint());
        }
        Shape::new().fill(block(w, h, 1.8, 41), blood())
    })
    .h(3.5)
    .w_full()
}

/// Parallel strokes across a `w` by `h` box, `gap` apart.
fn hatch(mut s: Shape, from: f32, w: f32, h: f32, gap: f32, width: f32, color: Color) -> Shape {
    let mut x = from - h;
    while x < w {
        // Cut to the box by hand: strokes lean at 45 degrees.
        let (a, b) = (x.max(from), (x + h).min(w));
        if b > a {
            s = s.line([a, h - (a - x)], [b, h - (b - x)], width, LineCap::Butt, color);
        }
        x += gap;
    }
    s
}

/// Hatching for an empty area.
pub fn hatched(e: El, color: Color) -> El {
    e.shape_with(move |[w, h], _| hatch(Shape::new(), 0.0, w, h, 9.0, 1.0, color))
}

/// A bar of ink, `part` full, over hatching.
pub fn bar(part: f32) -> El {
    let part = part.clamp(0.0, 1.0);
    canvas_with(move |[w, h], _| {
        let full = w * part;
        let mut s = hatch(Shape::new(), full, w, h, 5.0, 1.0, faint());
        if full >= 1.0 {
            s = s.fill(block(full, h, 2.0, 7), blood());
            // The ink runs dry towards its end.
            s = hatch(s, (full - 60.0).max(full * 0.4), full, h, 4.0, 1.2, ground());
        }
        s
    })
    .h(18.0)
    .w_full()
}

/// A drop that is `part` full.
pub fn drop(part: f32) -> El {
    let part = part.clamp(0.0, 1.0);
    canvas_with(move |[w, h], _| {
        let outline = drop_outline(w, h);
        let level = h * (1.0 - part);
        let mut s = Shape::new();
        if part < 1.0 {
            s = s.fill(outline.clone(), faint());
        }
        let inside = below(&outline, level);
        if inside.len() > 2 { s.fill(inside, blood()) } else { s }
    })
}

/// A drop's edge in a `w` by `h` box: a round bowl drawn up to a point.
fn drop_outline(w: f32, h: f32) -> Vec<[f32; 2]> {
    const STEPS: u32 = 64;
    (0..STEPS)
        .map(|i| {
            let t = i as f32 / STEPS as f32 * std::f32::consts::TAU;
            // 0 at the tip, 1 at the bottom.
            let y = (1.0 - t.cos()) / 2.0;
            let x = t.sin() * (t / 2.0).sin().abs().powf(1.35) * 1.18;
            [w / 2.0 + x * w / 2.0, y * h]
        })
        .collect()
}

/// The part of a convex-enough `outline` below `level`.
fn below(outline: &[[f32; 2]], level: f32) -> Vec<[f32; 2]> {
    let mut out = Vec::with_capacity(outline.len() + 2);
    for (i, &a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        if a[1] >= level {
            out.push(a);
        }
        if (a[1] >= level) != (b[1] >= level) {
            let k = (level - a[1]) / (b[1] - a[1]);
            out.push([a[0] + (b[0] - a[0]) * k, level]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_stay_in_their_box() {
        for (w, h) in [(1.0, 1.0), (40.0, 20.0), (700.0, 18.0)] {
            for p in block(w, h, 1.0_f32.min(h / 2.0), 3).into_iter().chain(drop_outline(w, h)) {
                assert!(p[0] >= -0.01 && p[0] <= w + 0.01 && p[1] >= -0.01 && p[1] <= h + 0.01, "{p:?} in {w}x{h}");
            }
        }
    }

    #[test]
    fn a_drop_fills_from_the_bottom() {
        let outline = drop_outline(20.0, 30.0);
        assert!(below(&outline, 15.0).iter().all(|p| p[1] >= 15.0 - 0.01));
        assert_eq!(below(&outline, -1.0), outline);
        assert!(below(&outline, 31.0).is_empty());
    }
}

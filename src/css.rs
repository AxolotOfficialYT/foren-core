//! A small CSS parser and style resolver: enough for real-world pages to look
//! reasonable without pulling in a browser engine.

use crate::html::{Element, Node};
use std::sync::Arc;

mod outline;
pub use outline::{Outline, OutlinePaint};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const WHITE: Color = Color { r: 255, g: 255, b: 255, a: 255 };
    pub const BLACK: Color = Color { r: 0, g: 0, b: 0, a: 255 };
    pub const TRANSPARENT: Color = Color { r: 0, g: 0, b: 0, a: 0 };

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }
}

const NAMED_COLORS: &[(&str, u32)] = &[
    ("aliceblue", 0xf0f8ff),
    ("antiquewhite", 0xfaebd7),
    ("aqua", 0x00ffff),
    ("aquamarine", 0x7fffd4),
    ("azure", 0xf0ffff),
    ("beige", 0xf5f5dc),
    ("bisque", 0xffe4c4),
    ("black", 0x000000),
    ("blanchedalmond", 0xffebcd),
    ("blue", 0x0000ff),
    ("blueviolet", 0x8a2be2),
    ("brown", 0xa52a2a),
    ("burlywood", 0xdeb887),
    ("cadetblue", 0x5f9ea0),
    ("chartreuse", 0x7fff00),
    ("chocolate", 0xd2691e),
    ("coral", 0xff7f50),
    ("cornflowerblue", 0x6495ed),
    ("cornsilk", 0xfff8dc),
    ("crimson", 0xdc143c),
    ("cyan", 0x00ffff),
    ("darkblue", 0x00008b),
    ("darkcyan", 0x008b8b),
    ("darkgoldenrod", 0xb8860b),
    ("darkgray", 0xa9a9a9),
    ("darkgreen", 0x006400),
    ("darkgrey", 0xa9a9a9),
    ("darkkhaki", 0xbdb76b),
    ("darkmagenta", 0x8b008b),
    ("darkolivegreen", 0x556b2f),
    ("darkorange", 0xff8c00),
    ("darkorchid", 0x9932cc),
    ("darkred", 0x8b0000),
    ("darksalmon", 0xe9967a),
    ("darkseagreen", 0x8fbc8f),
    ("darkslateblue", 0x483d8b),
    ("darkslategray", 0x2f4f4f),
    ("darkslategrey", 0x2f4f4f),
    ("darkturquoise", 0x00ced1),
    ("darkviolet", 0x9400d3),
    ("deeppink", 0xff1493),
    ("deepskyblue", 0x00bfff),
    ("dimgray", 0x696969),
    ("dimgrey", 0x696969),
    ("dodgerblue", 0x1e90ff),
    ("firebrick", 0xb22222),
    ("floralwhite", 0xfffaf0),
    ("forestgreen", 0x228b22),
    ("fuchsia", 0xff00ff),
    ("gainsboro", 0xdcdcdc),
    ("ghostwhite", 0xf8f8ff),
    ("gold", 0xffd700),
    ("goldenrod", 0xdaa520),
    ("gray", 0x808080),
    ("green", 0x008000),
    ("greenyellow", 0xadff2f),
    ("grey", 0x808080),
    ("honeydew", 0xf0fff0),
    ("hotpink", 0xff69b4),
    ("indianred", 0xcd5c5c),
    ("indigo", 0x4b0082),
    ("ivory", 0xfffff0),
    ("khaki", 0xf0e68c),
    ("lavender", 0xe6e6fa),
    ("lavenderblush", 0xfff0f5),
    ("lawngreen", 0x7cfc00),
    ("lemonchiffon", 0xfffacd),
    ("lightblue", 0xadd8e6),
    ("lightcoral", 0xf08080),
    ("lightcyan", 0xe0ffff),
    ("lightgoldenrodyellow", 0xfafad2),
    ("lightgray", 0xd3d3d3),
    ("lightgreen", 0x90ee90),
    ("lightgrey", 0xd3d3d3),
    ("lightpink", 0xffb6c1),
    ("lightsalmon", 0xffa07a),
    ("lightseagreen", 0x20b2aa),
    ("lightskyblue", 0x87cefa),
    ("lightslategray", 0x778899),
    ("lightslategrey", 0x778899),
    ("lightsteelblue", 0xb0c4de),
    ("lightyellow", 0xffffe0),
    ("lime", 0x00ff00),
    ("limegreen", 0x32cd32),
    ("linen", 0xfaf0e6),
    ("magenta", 0xff00ff),
    ("maroon", 0x800000),
    ("mediumaquamarine", 0x66cdaa),
    ("mediumblue", 0x0000cd),
    ("mediumorchid", 0xba55d3),
    ("mediumpurple", 0x9370db),
    ("mediumseagreen", 0x3cb371),
    ("mediumslateblue", 0x7b68ee),
    ("mediumspringgreen", 0x00fa9a),
    ("mediumturquoise", 0x48d1cc),
    ("mediumvioletred", 0xc71585),
    ("midnightblue", 0x191970),
    ("mintcream", 0xf5fffa),
    ("mistyrose", 0xffe4e1),
    ("moccasin", 0xffe4b5),
    ("navajowhite", 0xffdead),
    ("navy", 0x000080),
    ("oldlace", 0xfdf5e6),
    ("olive", 0x808000),
    ("olivedrab", 0x6b8e23),
    ("orange", 0xffa500),
    ("orangered", 0xff4500),
    ("orchid", 0xda70d6),
    ("palegoldenrod", 0xeee8aa),
    ("palegreen", 0x98fb98),
    ("paleturquoise", 0xafeeee),
    ("palevioletred", 0xdb7093),
    ("papayawhip", 0xffefd5),
    ("peachpuff", 0xffdab9),
    ("peru", 0xcd853f),
    ("pink", 0xffc0cb),
    ("plum", 0xdda0dd),
    ("powderblue", 0xb0e0e6),
    ("purple", 0x800080),
    ("rebeccapurple", 0x663399),
    ("red", 0xff0000),
    ("rosybrown", 0xbc8f8f),
    ("royalblue", 0x4169e1),
    ("saddlebrown", 0x8b4513),
    ("salmon", 0xfa8072),
    ("sandybrown", 0xf4a460),
    ("seagreen", 0x2e8b57),
    ("seashell", 0xfff5ee),
    ("sienna", 0xa0522d),
    ("silver", 0xc0c0c0),
    ("skyblue", 0x87ceeb),
    ("slateblue", 0x6a5acd),
    ("slategray", 0x708090),
    ("slategrey", 0x708090),
    ("snow", 0xfffafa),
    ("springgreen", 0x00ff7f),
    ("steelblue", 0x4682b4),
    ("tan", 0xd2b48c),
    ("teal", 0x008080),
    ("thistle", 0xd8bfd8),
    ("tomato", 0xff6347),
    ("turquoise", 0x40e0d0),
    ("violet", 0xee82ee),
    ("wheat", 0xf5deb3),
    ("white", 0xffffff),
    ("whitesmoke", 0xf5f5f5),
    ("yellow", 0xffff00),
    ("yellowgreen", 0x9acd32),
];

fn named_color(name: &str) -> Option<Color> {
    NAMED_COLORS.iter().find(|(n, _)| *n == name).map(|(_, hex)| {
        Color::rgb(
            ((hex >> 16) & 0xff) as u8,
            ((hex >> 8) & 0xff) as u8,
            (hex & 0xff) as u8,
        )
    })
}

fn parse_rgb_channel(token: &str) -> Option<u8> {
    let t = token.trim();
    if let Some(pct) = t.strip_suffix('%') {
        let v = parse_number(pct)?;
        Some((v / 100.0 * 255.0).round().clamp(0.0, 255.0) as u8)
    } else {
        let v = parse_number(t)?;
        Some(v.round().clamp(0.0, 255.0) as u8)
    }
}

fn parse_alpha_channel(token: &str) -> Option<u8> {
    let t = token.trim();
    if let Some(pct) = t.strip_suffix('%') {
        let v = parse_number(pct)?;
        Some((v / 100.0 * 255.0).round().clamp(0.0, 255.0) as u8)
    } else {
        let v = parse_number(t)?;
        Some((v * 255.0).round().clamp(0.0, 255.0) as u8)
    }
}

fn split_color_args(inner: &str) -> Option<(Vec<String>, Option<String>)> {
    if inner.contains(',') {
        let parts: Vec<String> = inner.split(',').map(|s| s.trim().to_string()).collect();
        if parts.len() == 4 {
            Some((parts[..3].to_vec(), Some(parts[3].clone())))
        } else if parts.len() == 3 {
            Some((parts, None))
        } else {
            None
        }
    } else {
        let (color_part, alpha_part) = match inner.split_once('/') {
            Some((a, b)) => (a, Some(b)),
            None => (inner, None),
        };
        let chans: Vec<String> = color_part
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();
        if chans.len() != 3 {
            return None;
        }
        let alpha = match alpha_part {
            Some(a) => {
                let at = a.trim();
                if at.is_empty() || at.split_whitespace().count() != 1 {
                    return None;
                }
                Some(at.to_string())
            }
            None => None,
        };
        Some((chans, alpha))
    }
}

fn parse_hue(token: &str) -> Option<f32> {
    let t = token.trim();
    let lower = t.to_ascii_lowercase();
    if let Some(n) = lower.strip_suffix("deg") {
        parse_number(n)
    } else if let Some(n) = lower.strip_suffix("turn") {
        parse_number(n).map(|v| v * 360.0)
    } else if let Some(n) = lower.strip_suffix("rad") {
        parse_number(n).map(|v| v * 180.0 / std::f32::consts::PI)
    } else if let Some(n) = lower.strip_suffix("grad") {
        parse_number(n).map(|v| v * 0.9)
    } else {
        parse_number(t)
    }
}

fn parse_percent_value(token: &str) -> Option<f32> {
    let t = token.trim();
    if let Some(pct) = t.strip_suffix('%') {
        Some(parse_number(pct)? / 100.0)
    } else {
        Some(parse_number(t)? / 100.0)
    }
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let h = ((h % 360.0) + 360.0) % 360.0 / 360.0;
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    if s <= 0.0001 {
        let v = (l * 255.0).round().clamp(0.0, 255.0) as u8;
        return (v, v, v);
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let hue2rgb = |mut t: f32| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    let to_u8 = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    (
        to_u8(hue2rgb(h + 1.0 / 3.0)),
        to_u8(hue2rgb(h)),
        to_u8(hue2rgb(h - 1.0 / 3.0)),
    )
}

/// Split a modern space-separated functional color: `c1 c2 c3 [/ alpha]`.
fn split_color_space_args(inner: &str) -> Option<(Vec<String>, Option<String>)> {
    let (color_part, alpha_part) = match inner.split_once('/') {
        Some((a, b)) => (a, Some(b)),
        None => (inner, None),
    };
    let channels: Vec<String> = color_part
        .split_whitespace()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if channels.is_empty() {
        return None;
    }
    let alpha = match alpha_part {
        Some(a) => {
            let at = a.trim();
            if at.is_empty() || at.split_whitespace().count() != 1 {
                return None;
            }
            Some(at.to_string())
        }
        None => None,
    };
    Some((channels, alpha))
}

fn srgb_channel_value(token: &str) -> Option<f32> {
    let t = token.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(0.0);
    }
    if let Some(pct) = t.strip_suffix('%') {
        Some(parse_number(pct)? / 100.0)
    } else {
        parse_number(t)
    }
}

fn linear_to_srgb_channel(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn srgb_float_color(r: f32, g: f32, b: f32, alpha: Option<&str>) -> Option<Color> {
    if !(r.is_finite() && g.is_finite() && b.is_finite()) {
        return None;
    }
    let to_u8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round().clamp(0.0, 255.0) as u8;
    let a = match alpha {
        Some(a) => parse_alpha_channel(a)?,
        None => 255,
    };
    Some(Color::rgba(to_u8(r), to_u8(g), to_u8(b), a))
}

fn parse_hwb_color(inner: &str) -> Option<Color> {
    let (chans, alpha) = split_color_space_args(inner)?;
    if chans.len() != 3 {
        return None;
    }
    let h = parse_hue(&chans[0])?;
    let w = parse_percent_value(&chans[1])?;
    let b = parse_percent_value(&chans[2])?;
    if !(w.is_finite() && b.is_finite()) {
        return None;
    }
    let (r, g, bl) = if w + b >= 1.0 {
        let gray = (w / (w + b)).clamp(0.0, 1.0) * 255.0;
        (gray, gray, gray)
    } else {
        let (r0, g0, b0) = hsl_to_rgb(h, 1.0, 0.5);
        let f = 1.0 - w - b;
        (
            r0 as f32 * f + w * 255.0,
            g0 as f32 * f + w * 255.0,
            b0 as f32 * f + w * 255.0,
        )
    };
    srgb_float_color(r / 255.0, g / 255.0, bl / 255.0, alpha.as_deref())
}

fn lab_f_inv(t: f32) -> f32 {
    const DELTA: f32 = 6.0 / 29.0;
    if t > DELTA {
        t * t * t
    } else {
        3.0 * DELTA * DELTA * (t - 4.0 / 29.0)
    }
}

fn lab_to_srgb_linear(l: f32, a: f32, b: f32) -> (f32, f32, f32) {
    let fy = (l + 16.0) / 116.0;
    let fx = fy + a / 500.0;
    let fz = fy - b / 200.0;
    // D50 white point.
    let x50 = 0.96422 * lab_f_inv(fx);
    let y50 = 1.0 * lab_f_inv(fy);
    let z50 = 0.82521 * lab_f_inv(fz);
    // Bradford-adapt D50 -> D65.
    let x = 0.9555766 * x50 - 0.0230393 * y50 + 0.0631636 * z50;
    let y = -0.0282895 * x50 + 1.0099416 * y50 + 0.0210077 * z50;
    let z = 0.0122982 * x50 - 0.0204830 * y50 + 1.3299098 * z50;
    (
        3.2404542 * x - 1.5371385 * y - 0.4985314 * z,
        -0.9692660 * x + 1.8760108 * y + 0.0415560 * z,
        0.0556434 * x - 0.2040259 * y + 1.0572252 * z,
    )
}

fn oklab_to_srgb_linear(l: f32, a: f32, b: f32) -> (f32, f32, f32) {
    let l_ = l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = l - 0.0894841775 * a - 1.2914855480 * b;
    let ll = l_ * l_ * l_;
    let mm = m_ * m_ * m_;
    let ss = s_ * s_ * s_;
    (
        4.0767416621 * ll - 3.3077115913 * mm + 0.2309699292 * ss,
        -1.2684380046 * ll + 2.6097574011 * mm - 0.3413193965 * ss,
        -0.0041960863 * ll - 0.7034186147 * mm + 1.7076147010 * ss,
    )
}

fn parse_color_lab_like(inner: &str, oklab: bool, lch: bool) -> Option<Color> {
    let (chans, alpha) = split_color_space_args(inner)?;
    if chans.len() != 3 {
        return None;
    }
    let lum_raw = chans[0].trim();
    let l = if lum_raw.eq_ignore_ascii_case("none") {
        0.0
    } else if let Some(pct) = lum_raw.strip_suffix('%') {
        let v = parse_number(pct)? / 100.0;
        if oklab { v } else { v * 100.0 }
    } else {
        let v = parse_number(lum_raw)?;
        if oklab { v } else { v }
    };
    let (a, b) = if lch {
        let c_raw = chans[1].trim();
        let c = if c_raw.eq_ignore_ascii_case("none") {
            0.0
        } else if let Some(pct) = c_raw.strip_suffix('%') {
            let v = parse_number(pct)? / 100.0;
            if oklab { v * 0.4 } else { v * 150.0 }
        } else {
            parse_number(c_raw)?
        };
        let h = parse_hue(&chans[2])?.to_radians();
        (c.max(0.0) * h.cos(), c.max(0.0) * h.sin())
    } else {
        let comp = |tok: &str, max: f32| -> Option<f32> {
            let t = tok.trim();
            if t.eq_ignore_ascii_case("none") {
                return Some(0.0);
            }
            if let Some(pct) = t.strip_suffix('%') {
                Some(parse_number(pct)? / 100.0 * max)
            } else {
                parse_number(t)
            }
        };
        let max = if oklab { 0.4 } else { 125.0 };
        (comp(&chans[1], max)?, comp(&chans[2], max)?)
    };
    let clamp_l = if oklab { l.clamp(0.0, 1.0) } else { l.clamp(0.0, 100.0) };
    let (rl, gl, bl) = if oklab {
        oklab_to_srgb_linear(clamp_l, a, b)
    } else {
        lab_to_srgb_linear(clamp_l, a, b)
    };
    srgb_float_color(
        linear_to_srgb_channel(rl),
        linear_to_srgb_channel(gl),
        linear_to_srgb_channel(bl),
        alpha.as_deref(),
    )
}

fn parse_css_color_function(inner: &str) -> Option<Color> {
    let (chans, alpha) = split_color_space_args(inner)?;
    if chans.len() != 4 {
        return None;
    }
    let space = chans[0].trim().to_ascii_lowercase();
    if !matches!(space.as_str(), "srgb" | "srgb-linear" | "display-p3") {
        return None;
    }
    let r = srgb_channel_value(&chans[1])?;
    let g = srgb_channel_value(&chans[2])?;
    let b = srgb_channel_value(&chans[3])?;
    let (r, g, b) = if space == "srgb-linear" {
        (
            linear_to_srgb_channel(r),
            linear_to_srgb_channel(g),
            linear_to_srgb_channel(b),
        )
    } else {
        (r, g, b)
    };
    srgb_float_color(r, g, b, alpha.as_deref())
}

struct ColorMixStop {
    color: Color,
    pct: Option<f32>,
}

const MAX_COLOR_NESTING: usize = 32;

fn parse_color_mix_stop(raw: &str, depth: usize) -> Option<ColorMixStop> {
    let tokens = split_value_tokens(raw);
    if tokens.is_empty() || tokens.len() > 2 {
        return None;
    }
    let color = parse_color_at_depth(tokens[0], depth + 1)?;
    let pct = if tokens.len() == 2 {
        let t = tokens[1].trim();
        let p = t.strip_suffix('%')?;
        let v = parse_number(p)?;
        if !v.is_finite() {
            return None;
        }
        Some(v.clamp(0.0, 100.0))
    } else {
        None
    };
    Some(ColorMixStop { color, pct })
}

/// CSS Color 5 `color-mix()` restricted to premultiplied sRGB (and treating
/// `srgb-linear` as sRGB, since layout only consumes 8-bit sRGB colors).
fn parse_color_mix(inner: &str, depth: usize) -> Option<Color> {
    let parts = split_args(inner);
    if parts.len() != 3 {
        return None;
    }
    let space_tokens = split_value_tokens(parts[0].trim());
    if space_tokens.len() != 2 || !space_tokens[0].eq_ignore_ascii_case("in") {
        return None;
    }
    let space = space_tokens[1].trim().to_ascii_lowercase();
    if space != "srgb" && space != "srgb-linear" {
        return None;
    }
    let a = parse_color_mix_stop(parts[1], depth)?;
    let b = parse_color_mix_stop(parts[2], depth)?;
    let (p1, p2) = match (a.pct, b.pct) {
        (None, None) => (50.0_f32, 50.0_f32),
        (Some(p), None) => (p, 100.0 - p),
        (None, Some(p)) => (100.0 - p, p),
        (Some(p1), Some(p2)) => (p1, p2),
    };
    let sum = p1 + p2;
    if !sum.is_finite() || sum <= 0.0 {
        return None;
    }
    let p1 = p1 / sum;
    let p2 = p2 / sum;
    let a1 = a.color.a as f32 / 255.0;
    let a2 = b.color.a as f32 / 255.0;
    let alpha = (p1 * a1 + p2 * a2).clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return Some(Color::TRANSPARENT);
    }
    let mix = |c1: u8, c2: u8| -> u8 {
        let v = (p1 * (c1 as f32 / 255.0) * a1 + p2 * (c2 as f32 / 255.0) * a2) / alpha;
        (v.clamp(0.0, 1.0) * 255.0).round().clamp(0.0, 255.0) as u8
    };
    Some(Color::rgba(
        mix(a.color.r, b.color.r),
        mix(a.color.g, b.color.g),
        mix(a.color.b, b.color.b),
        (alpha * 255.0).round().clamp(0.0, 255.0) as u8,
    ))
}

pub fn parse_color(input: &str) -> Option<Color> {
    parse_color_at_depth(input, 0)
}

fn parse_color_at_depth(input: &str, depth: usize) -> Option<Color> {
    if depth > MAX_COLOR_NESTING {
        return None;
    }
    let s = input.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    if s == "transparent" {
        return Some(Color::TRANSPARENT);
    }
    if let Some(hex) = s.strip_prefix('#') {
        let nibble = |c: char| c.to_digit(16).map(|v| (v * 17) as u8);
        let byte = |a: char, b: char| u8::from_str_radix(&format!("{a}{b}"), 16).ok();
        return match hex.len() {
            3 => {
                let mut it = hex.chars();
                Some(Color::rgb(
                    nibble(it.next()?)?,
                    nibble(it.next()?)?,
                    nibble(it.next()?)?,
                ))
            }
            4 => {
                let mut it = hex.chars();
                Some(Color::rgba(
                    nibble(it.next()?)?,
                    nibble(it.next()?)?,
                    nibble(it.next()?)?,
                    nibble(it.next()?)?,
                ))
            }
            6 => Some(Color::rgb(
                byte(hex.chars().nth(0)?, hex.chars().nth(1)?)?,
                byte(hex.chars().nth(2)?, hex.chars().nth(3)?)?,
                byte(hex.chars().nth(4)?, hex.chars().nth(5)?)?,
            )),
            8 => Some(Color::rgba(
                byte(hex.chars().nth(0)?, hex.chars().nth(1)?)?,
                byte(hex.chars().nth(2)?, hex.chars().nth(3)?)?,
                byte(hex.chars().nth(4)?, hex.chars().nth(5)?)?,
                byte(hex.chars().nth(6)?, hex.chars().nth(7)?)?,
            )),
            _ => None,
        };
    }
    if let Some(inner) = s
        .strip_prefix("rgb(")
        .or_else(|| s.strip_prefix("rgba("))
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let (chans, alpha) = split_color_args(inner)?;
        let r = parse_rgb_channel(&chans[0])?;
        let g = parse_rgb_channel(&chans[1])?;
        let b = parse_rgb_channel(&chans[2])?;
        let a = match alpha {
            Some(a) => parse_alpha_channel(&a)?,
            None => 255,
        };
        return Some(Color::rgba(r, g, b, a));
    }
    if let Some(inner) = s
        .strip_prefix("hsl(")
        .or_else(|| s.strip_prefix("hsla("))
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let (chans, alpha) = split_color_args(inner)?;
        let h = parse_hue(&chans[0])?;
        let sat = parse_percent_value(&chans[1])?;
        let light = parse_percent_value(&chans[2])?;
        let (r, g, b) = hsl_to_rgb(h, sat, light);
        let a = match alpha {
            Some(a) => parse_alpha_channel(&a)?,
            None => 255,
        };
        return Some(Color::rgba(r, g, b, a));
    }
    if let Some(inner) = strip_balanced_fn(&s, "hwb") {
        return parse_hwb_color(inner);
    }
    if let Some(inner) = strip_balanced_fn(&s, "lab") {
        return parse_color_lab_like(inner, false, false);
    }
    if let Some(inner) = strip_balanced_fn(&s, "lch") {
        return parse_color_lab_like(inner, false, true);
    }
    if let Some(inner) = strip_balanced_fn(&s, "oklab") {
        return parse_color_lab_like(inner, true, false);
    }
    if let Some(inner) = strip_balanced_fn(&s, "oklch") {
        return parse_color_lab_like(inner, true, true);
    }
    if let Some(inner) = strip_balanced_fn(&s, "color") {
        return parse_css_color_function(inner);
    }
    if let Some(inner) = strip_balanced_fn(&s, "color-mix") {
        return parse_color_mix(inner, depth);
    }
    named_color(&s)
}

/// Public color parser for SVG/canvas/background consumers.
///
/// Trims `s` and accepts the same syntaxes as [`parse_color`]: hex
/// (`#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`), `rgb()`/`rgba()`,
/// `hsl()`/`hsla()`, `color-mix()`, named colors, and `transparent`.
///
/// `currentColor` is context-dependent (it resolves against the computed
/// `color`), so this standalone parser maps it to `Color::BLACK`, the initial
/// value of `color`, instead of returning `None`. Invalid input (including
/// non-ASCII strings) returns `None` without panicking.
pub fn parse_css_color(s: &str) -> Option<Color> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("currentcolor") {
        return Some(Color::BLACK);
    }
    parse_color(trimmed)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColorStop {
    pub offset: f32,
    pub color: Color,
    /// Raw pixel stop position when authored as a length; resolved by
    /// `Gradient::normalized_for_box`.
    pub px: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RadialExtent {
    FarthestCorner,
    ClosestSide,
    FarthestSide,
    ClosestCorner,
    ExplicitPx(f32, f32),
}

impl Default for RadialExtent {
    fn default() -> Self {
        RadialExtent::FarthestCorner
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RadialSpec {
    pub circle: bool,
    pub extent: RadialExtent,
    pub center_x_pct: f32,
    pub center_y_pct: f32,
}

impl Default for RadialSpec {
    fn default() -> Self {
        Self {
            circle: false,
            extent: RadialExtent::FarthestCorner,
            center_x_pct: 50.0,
            center_y_pct: 50.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GradientKind {
    Linear,
    RepeatingLinear,
    Radial(RadialSpec),
    RepeatingRadial(RadialSpec),
}

impl Default for GradientKind {
    fn default() -> Self {
        GradientKind::Linear
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gradient {
    /// CSS angle: 0deg points up, 90deg points right. Radial gradients use 180.
    pub angle_deg: f32,
    pub kind: GradientKind,
    pub stops: Vec<ColorStop>,
}

impl Gradient {
    pub fn sample(&self, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        if self.stops.is_empty() {
            return Color::TRANSPARENT;
        }
        if t <= self.stops[0].offset {
            return self.stops[0].color;
        }
        for pair in self.stops.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            if t <= b.offset {
                let span = (b.offset - a.offset).max(0.0001);
                let k = ((t - a.offset) / span).clamp(0.0, 1.0);
                let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
                return Color::rgba(
                    mix(a.color.r, b.color.r),
                    mix(a.color.g, b.color.g),
                    mix(a.color.b, b.color.b),
                    mix(a.color.a, b.color.a),
                );
            }
        }
        self.stops.last().unwrap().color
    }

    pub fn normalized_for_box(&self, box_w: f32, box_h: f32) -> Gradient {
        if !self.stops.iter().any(|s| s.px.is_some()) {
            return self.clone();
        }
        let line_len = match &self.kind {
            GradientKind::Linear | GradientKind::RepeatingLinear => {
                let rad = self.angle_deg * std::f32::consts::PI / 180.0;
                let len = (box_w * rad.sin()).abs() + (box_h * rad.cos()).abs();
                if len.is_finite() && len > 0.0 {
                    len
                } else {
                    1.0
                }
            }
            GradientKind::Radial(spec) | GradientKind::RepeatingRadial(spec) => {
                let diag = 2.0
                    * ((box_w * 0.5).powi(2) + (box_h * 0.5).powi(2)).sqrt();
                let len = match &spec.extent {
                    RadialExtent::FarthestCorner | RadialExtent::ClosestCorner => diag,
                    RadialExtent::ClosestSide => box_w.min(box_h),
                    RadialExtent::FarthestSide => box_w.max(box_h),
                    RadialExtent::ExplicitPx(w, h) => {
                        if spec.circle {
                            *w
                        } else {
                            w.max(*h)
                        }
                    }
                };
                if len.is_finite() && len > 0.0 {
                    len
                } else {
                    1.0
                }
            }
        };
        let mut out = self.clone();
        for stop in &mut out.stops {
            if let Some(px) = stop.px.take() {
                stop.offset = px / line_len;
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    Static,
    Relative,
    Absolute,
    Fixed,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Length {
    Px(f32),
    Em(f32),
    Rem(f32),
    Percent(f32),
    Vw(f32),
    Vh(f32),
    Vmin(f32),
    Vmax(f32),
    Min(Vec<Length>),
    Max(Vec<Length>),
    Clamp(Box<Length>, Box<Length>, Box<Length>),
    /// A linear combination of lengths, e.g. `calc(100% - 20px)`.
    Calc(Vec<(f32, Length)>),
}

fn parse_number(s: &str) -> Option<f32> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let fixed;
    let s = if let Some(rest) = s.strip_prefix('.') {
        fixed = format!("0.{rest}");
        fixed.as_str()
    } else if let Some(rest) = s.strip_prefix("-.") {
        fixed = format!("-0.{rest}");
        fixed.as_str()
    } else if let Some(rest) = s.strip_prefix("+.") {
        fixed = format!("0.{rest}");
        fixed.as_str()
    } else {
        s
    };
    s.parse::<f32>().ok()
}

fn strip_fn<'a>(input: &'a str, name: &str) -> Option<&'a str> {
    let t = input.trim();
    if t.len() <= name.len() {
        return None;
    }
    let (prefix, rest) = t.split_at(name.len());
    if !prefix.eq_ignore_ascii_case(name) {
        return None;
    }
    let rest = rest.trim_start().strip_prefix('(')?;
    rest.trim_end().strip_suffix(')')
}

/// Extract the balanced contents of a top-level function call `name(...)`.
/// Unlike `strip_fn`, this rejects unbalanced parentheses and trailing junk,
/// which matters for nested functions such as `color-mix(...)`.
fn strip_balanced_fn<'a>(input: &'a str, name: &str) -> Option<&'a str> {
    let t = input.trim();
    if t.len() <= name.len() {
        return None;
    }
    let prefix = t.get(..name.len())?;
    let rest = t.get(name.len()..)?;
    if !prefix.eq_ignore_ascii_case(name) {
        return None;
    }
    let inner = rest.trim_start().strip_prefix('(')?;
    let mut depth = 1i32;
    for (i, ch) in inner.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    if !inner[i + 1..].trim().is_empty() {
                        return None;
                    }
                    return Some(&inner[..i]);
                }
            }
            _ => {}
        }
    }
    None
}

fn split_args(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

#[derive(Debug, Clone)]
enum CalcVal {
    Len(Length),
    Num(f32),
}

fn calc_push_scaled(out: &mut Vec<(f32, Length)>, l: Length, k: f32) {
    match l {
        Length::Calc(terms) => {
            for (c, t) in terms {
                out.push((c * k, t));
            }
        }
        other => out.push((k, other)),
    }
}

fn calc_scale(v: CalcVal, k: f32) -> CalcVal {
    match v {
        CalcVal::Num(n) => CalcVal::Num(n * k),
        CalcVal::Len(l) => {
            let mut terms = Vec::new();
            calc_push_scaled(&mut terms, l, k);
            CalcVal::Len(Length::Calc(terms))
        }
    }
}

fn calc_add(a: CalcVal, b: CalcVal, sign: f32) -> Option<CalcVal> {
    match (a, b) {
        (CalcVal::Len(x), CalcVal::Len(y)) => {
            let mut terms = Vec::new();
            calc_push_scaled(&mut terms, x, 1.0);
            calc_push_scaled(&mut terms, y, sign);
            Some(CalcVal::Len(match terms.len() {
                1 => {
                    let (k, l) = terms.pop().unwrap();
                    if (k - 1.0).abs() < 1e-6 {
                        l
                    } else if k == 0.0 {
                        Length::Px(0.0)
                    } else {
                        Length::Calc(vec![(k, l)])
                    }
                }
                _ => Length::Calc(terms),
            }))
        }
        (CalcVal::Num(x), CalcVal::Num(y)) => Some(CalcVal::Num(x + sign * y)),
        _ => None,
    }
}

fn calc_mul(a: CalcVal, b: CalcVal, op: char) -> Option<CalcVal> {
    if op == '*' {
        match (a, b) {
            (CalcVal::Len(l), CalcVal::Num(n)) | (CalcVal::Num(n), CalcVal::Len(l)) => {
                Some(calc_scale(CalcVal::Len(l), n))
            }
            (CalcVal::Num(x), CalcVal::Num(y)) => Some(CalcVal::Num(x * y)),
            _ => None,
        }
    } else {
        match (a, b) {
            (CalcVal::Len(l), CalcVal::Num(n)) => {
                if n.abs() < 1e-9 {
                    None
                } else {
                    Some(calc_scale(CalcVal::Len(l), 1.0 / n))
                }
            }
            (CalcVal::Num(x), CalcVal::Num(y)) => {
                if y.abs() < 1e-9 {
                    None
                } else {
                    Some(CalcVal::Num(x / y))
                }
            }
            _ => None,
        }
    }
}

fn calc_to_length(v: CalcVal) -> Option<Length> {
    match v {
        CalcVal::Len(l) => Some(l),
        CalcVal::Num(n) if n == 0.0 => Some(Length::Px(0.0)),
        _ => None,
    }
}

fn calc_function(name: &str, args: Vec<CalcVal>) -> Option<CalcVal> {
    match name.to_ascii_lowercase().as_str() {
        "calc" if args.len() == 1 => args.into_iter().next(),
        "min" if args.len() >= 2 => {
            let mut ls = Vec::with_capacity(args.len());
            for a in args {
                ls.push(calc_to_length(a)?);
            }
            Some(CalcVal::Len(Length::Min(ls)))
        }
        "max" if args.len() >= 2 => {
            let mut ls = Vec::with_capacity(args.len());
            for a in args {
                ls.push(calc_to_length(a)?);
            }
            Some(CalcVal::Len(Length::Max(ls)))
        }
        "clamp" if args.len() == 3 => {
            let mut it = args.into_iter();
            let min = Box::new(calc_to_length(it.next()?)?);
            let val = Box::new(calc_to_length(it.next()?)?);
            let max = Box::new(calc_to_length(it.next()?)?);
            Some(CalcVal::Len(Length::Clamp(min, val, max)))
        }
        _ => None,
    }
}

struct CalcParser<'a> {
    s: &'a str,
    pos: usize,
}

impl<'a> CalcParser<'a> {
    fn new(s: &'a str) -> Self {
        Self { s, pos: 0 }
    }

    fn peek(&self) -> Option<char> {
        self.s[self.pos..].chars().next()
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn parse_expr(&mut self, depth: usize) -> Option<CalcVal> {
        if depth > 24 {
            return None;
        }
        let mut left = self.parse_term(depth)?;
        loop {
            self.skip_ws();
            let op = match self.peek() {
                Some('+') => '+',
                Some('-') => '-',
                _ => break,
            };
            self.pos += 1;
            let right = self.parse_term(depth)?;
            left = calc_add(left, right, if op == '-' { -1.0 } else { 1.0 })?;
        }
        Some(left)
    }

    fn parse_term(&mut self, depth: usize) -> Option<CalcVal> {
        let mut left = self.parse_atom(depth)?;
        loop {
            self.skip_ws();
            let op = match self.peek() {
                Some('*') => '*',
                Some('/') => '/',
                _ => break,
            };
            self.pos += 1;
            let right = self.parse_atom(depth)?;
            left = calc_mul(left, right, op)?;
        }
        Some(left)
    }

    fn parse_atom(&mut self, depth: usize) -> Option<CalcVal> {
        if depth > 24 {
            return None;
        }
        self.skip_ws();
        let ch = self.peek()?;
        if ch == '(' {
            self.pos += 1;
            let v = self.parse_expr(depth + 1)?;
            self.skip_ws();
            if self.peek()? != ')' {
                return None;
            }
            self.pos += 1;
            return Some(v);
        }
        if ch == '+' || ch == '-' {
            self.pos += 1;
            let v = self.parse_atom(depth + 1)?;
            return Some(calc_scale(v, if ch == '-' { -1.0 } else { 1.0 }));
        }
        let bytes = self.s.as_bytes();
        // Function call: min(), max(), clamp(), calc()
        let start = self.pos;
        let mut i = start;
        while i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'-') {
            i += 1;
        }
        if i > start {
            let name = &self.s[start..i];
            let mut j = i;
            while j < bytes.len() && (bytes[j] as char).is_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'(' {
                self.pos = j + 1;
                let mut args = Vec::new();
                loop {
                    let v = self.parse_expr(depth + 1)?;
                    args.push(v);
                    self.skip_ws();
                    match self.peek()? {
                        ',' => self.pos += 1,
                        ')' => {
                            self.pos += 1;
                            break;
                        }
                        _ => return None,
                    }
                }
                return calc_function(name, args);
            }
            return None;
        }
        // Number with optional unit
        let mut i = start;
        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
            i += 1;
        }
        if i == start {
            return None;
        }
        let num = parse_number(&self.s[start..i])?;
        let unit_start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'%') {
            i += 1;
        }
        let unit = self.s[unit_start..i].to_ascii_lowercase();
        self.pos = i;
        match unit.as_str() {
            "" => {
                if num == 0.0 {
                    Some(CalcVal::Len(Length::Px(0.0)))
                } else {
                    Some(CalcVal::Num(num))
                }
            }
            "px" => Some(CalcVal::Len(Length::Px(num))),
            "em" => Some(CalcVal::Len(Length::Em(num))),
            "rem" => Some(CalcVal::Len(Length::Rem(num))),
            "%" => Some(CalcVal::Len(Length::Percent(num))),
            "vw" => Some(CalcVal::Len(Length::Vw(num))),
            "vh" => Some(CalcVal::Len(Length::Vh(num))),
            "vmin" => Some(CalcVal::Len(Length::Vmin(num))),
            "vmax" => Some(CalcVal::Len(Length::Vmax(num))),
            "pt" => Some(CalcVal::Len(Length::Px(num * 4.0 / 3.0))),
            "pc" => Some(CalcVal::Len(Length::Px(num * 16.0))),
            "in" => Some(CalcVal::Len(Length::Px(num * 96.0))),
            "cm" => Some(CalcVal::Len(Length::Px(num * 96.0 / 2.54))),
            "mm" => Some(CalcVal::Len(Length::Px(num * 96.0 / 25.4))),
            "q" => Some(CalcVal::Len(Length::Px(num * 96.0 / 101.6))),
            "ch" => Some(CalcVal::Len(Length::Em(num * 0.5))),
            _ => None,
        }
    }
}

const MAX_LENGTH_NESTING: usize = 32;

pub fn parse_length(input: &str) -> Option<Length> {
    parse_length_at_depth(input, 0)
}

fn parse_length_at_depth(input: &str, depth: usize) -> Option<Length> {
    if depth > MAX_LENGTH_NESTING {
        return None;
    }
    let t = input.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(inner) = strip_fn(t, "calc") {
        let mut parser = CalcParser::new(inner);
        let value = parser.parse_expr(0)?;
        parser.skip_ws();
        if parser.pos != inner.len() {
            return None;
        }
        return calc_to_length(value);
    }
    if let Some(inner) = strip_fn(t, "clamp") {
        let args = split_args(inner);
        if args.len() == 3 {
            return Some(Length::Clamp(
                Box::new(parse_length_at_depth(args[0], depth + 1)?),
                Box::new(parse_length_at_depth(args[1], depth + 1)?),
                Box::new(parse_length_at_depth(args[2], depth + 1)?),
            ));
        }
        return None;
    }
    if let Some(inner) = strip_fn(t, "min") {
        let args = split_args(inner);
        if args.len() >= 2 {
            let values: Option<Vec<Length>> = args
                .iter()
                .map(|a| parse_length_at_depth(a, depth + 1))
                .collect();
            return values.map(Length::Min);
        }
        return None;
    }
    if let Some(inner) = strip_fn(t, "max") {
        let args = split_args(inner);
        if args.len() >= 2 {
            let values: Option<Vec<Length>> = args
                .iter()
                .map(|a| parse_length_at_depth(a, depth + 1))
                .collect();
            return values.map(Length::Max);
        }
        return None;
    }
    let lower = t.to_ascii_lowercase();
    if lower == "0" || parse_number(t) == Some(0.0) {
        return Some(Length::Px(0.0));
    }
    let units: &[(&str, fn(f32) -> Length)] = &[
        ("px", Length::Px),
        ("rem", Length::Rem),
        ("em", Length::Em),
        ("%", Length::Percent),
        ("vw", Length::Vw),
        ("vh", Length::Vh),
        ("vmin", Length::Vmin),
        ("vmax", Length::Vmax),
        ("pt", |v| Length::Px(v * 4.0 / 3.0)),
        ("pc", |v| Length::Px(v * 16.0)),
        ("in", |v| Length::Px(v * 96.0)),
        ("cm", |v| Length::Px(v * 96.0 / 2.54)),
        ("mm", |v| Length::Px(v * 96.0 / 25.4)),
        ("q", |v| Length::Px(v * 96.0 / 101.6)),
        ("ch", |v| Length::Em(v * 0.5)),
    ];
    for (suffix, ctor) in units {
        if let Some(num) = lower.strip_suffix(suffix) {
            if let Some(v) = parse_number(num) {
                return Some(ctor(v));
            }
        }
    }
    None
}

pub fn resolve_length(
    len: &Length,
    font_size: f32,
    root_size: f32,
    percent_base: f32,
    vp: Viewport,
) -> f32 {
    match len {
        Length::Px(v) => *v,
        Length::Em(v) => v * font_size,
        Length::Rem(v) => v * root_size,
        Length::Percent(v) => v / 100.0 * percent_base,
        Length::Vw(v) => v / 100.0 * vp.width,
        Length::Vh(v) => v / 100.0 * vp.height,
        Length::Vmin(v) => v / 100.0 * vp.width.min(vp.height),
        Length::Vmax(v) => v / 100.0 * vp.width.max(vp.height),
        Length::Min(values) => values
            .iter()
            .map(|l| resolve_length(l, font_size, root_size, percent_base, vp))
            .fold(f32::INFINITY, f32::min),
        Length::Max(values) => values
            .iter()
            .map(|l| resolve_length(l, font_size, root_size, percent_base, vp))
            .fold(f32::NEG_INFINITY, f32::max),
        Length::Clamp(min, val, max) => {
            let min_v = resolve_length(min, font_size, root_size, percent_base, vp);
            let val_v = resolve_length(val, font_size, root_size, percent_base, vp);
            let max_v = resolve_length(max, font_size, root_size, percent_base, vp);
            min_v.max(val_v.min(max_v))
        }
        Length::Calc(terms) => terms
            .iter()
            .map(|(k, l)| k * resolve_length(l, font_size, root_size, percent_base, vp))
            .sum(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Block,
    Inline,
    InlineBlock,
    Flex,
    Grid,
    InlineGrid,
    None,
    ListItem,
    Table,
    InlineTable,
    TableRowGroup,
    TableHeaderGroup,
    TableFooterGroup,
    TableRow,
    TableCell,
    TableCaption,
}

impl Display {
    /// True for display values that participate in an inline formatting context.
    pub fn is_inline_level(self) -> bool {
        matches!(
            self,
            Display::Inline | Display::InlineBlock | Display::InlineTable | Display::InlineGrid
        )
    }

    /// True for tables (including inline tables) that need table layout.
    pub fn is_table(self) -> bool {
        matches!(self, Display::Table | Display::InlineTable)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GridTrack {
    Px(f32),
    Percent(f32),
    Fr(f32),
    Auto,
    MinMax(Box<GridTrack>, Box<GridTrack>),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum GridTemplate {
    #[default]
    None,
    Tracks(Vec<GridTrack>),
    RepeatAutoFill(GridTrack),
    RepeatAutoFit(GridTrack),
    Repeat(usize, Vec<GridTrack>),
}

/// One `<grid-line>` value for grid placement. `Line` is a 1-based CSS grid
/// line (negative values count from the end of the explicit grid); `Span` is
/// a positive span count; `Name` is a `<custom-ident>` resolved against
/// `grid-template-areas` (or auto when unmatched). Invalid/oversized values
/// are rejected by the parser and the declaration is ignored (auto).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum GridLine {
    #[default]
    Auto,
    Line(i32),
    Span(usize),
    Name(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform2D {
    pub translate_x_px: f32,
    pub translate_y_px: f32,
    pub translate_x_pct: f32,
    pub translate_y_pct: f32,
    pub scale: f32,
    pub rotate_deg: f32,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self {
            translate_x_px: 0.0,
            translate_y_px: 0.0,
            translate_x_pct: 0.0,
            translate_y_pct: 0.0,
            scale: 1.0,
            rotate_deg: 0.0,
        }
    }
}

/// One CSS transform function in declaration order. Unlike the legacy
/// additive [`Transform2D`] summary (kept for animation interpolation and
/// existing callers), this preserves percentages, non-uniform scale, skew,
/// matrices and function ordering so layout can build the exact 2D matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransformOp {
    Translate {
        x_px: f32,
        y_px: f32,
        x_pct: f32,
        y_pct: f32,
    },
    Scale {
        x: f32,
        y: f32,
    },
    Rotate {
        deg: f32,
    },
    Skew {
        x_deg: f32,
        y_deg: f32,
    },
    /// `matrix(a, b, c, d, e, f)` in CSS order.
    Matrix {
        a: f32,
        b: f32,
        c: f32,
        d: f32,
        e: f32,
        f: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TimingFunction {
    Linear,
    Ease,
    EaseIn,
    EaseOut,
    EaseInOut,
    StepStart,
    StepEnd,
    CubicBezier(f32, f32, f32, f32),
}

impl Default for TimingFunction {
    fn default() -> Self {
        TimingFunction::Ease
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationDirection {
    Normal,
    Reverse,
    Alternate,
    AlternateReverse,
}

impl Default for AnimationDirection {
    fn default() -> Self {
        AnimationDirection::Normal
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationFill {
    None,
    Forwards,
    Backwards,
    Both,
}

impl Default for AnimationFill {
    fn default() -> Self {
        AnimationFill::None
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnimationSpec {
    pub name: String,
    pub duration_ms: f32,
    pub delay_ms: f32,
    pub iteration_count: f32,
    pub direction: AnimationDirection,
    pub fill_mode: AnimationFill,
    pub timing: TimingFunction,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct KeyframeProps {
    pub opacity: Option<f32>,
    pub transform: Option<Transform2D>,
    pub stroke_dashoffset: Option<f32>,
    pub r: Option<f32>,
    pub background_pos_x_pct: Option<f32>,
    pub background_pos_y_pct: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Keyframe {
    pub offset: f32,
    pub props: KeyframeProps,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyframesRule {
    pub name: String,
    pub frames: Vec<Keyframe>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalAlign {
    Top,
    Middle,
    Bottom,
    Baseline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Float {
    None,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clear {
    None,
    Left,
    Right,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overflow {
    Visible,
    Hidden,
    Clip,
    Scroll,
    Auto,
}

impl Default for Overflow {
    fn default() -> Self {
        Overflow::Visible
    }
}

/// CSS `pointer-events` (hit-testing participation). Inherited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerEvents {
    Auto,
    None,
}

impl Default for PointerEvents {
    fn default() -> Self {
        PointerEvents::Auto
    }
}

/// CSS `cursor` keyword. Inherited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CursorKind {
    #[default]
    Auto,
    Default,
    Pointer,
    Text,
    Move,
    Grab,
    Grabbing,
    NotAllowed,
    Wait,
    Help,
}

impl CursorKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            CursorKind::Auto => "auto",
            CursorKind::Default => "default",
            CursorKind::Pointer => "pointer",
            CursorKind::Text => "text",
            CursorKind::Move => "move",
            CursorKind::Grab => "grab",
            CursorKind::Grabbing => "grabbing",
            CursorKind::NotAllowed => "not-allowed",
            CursorKind::Wait => "wait",
            CursorKind::Help => "help",
        }
    }

    /// Backwards-compatible string view (formerly `cursor: Option<String>`).
    pub fn as_deref(&self) -> Option<&'static str> {
        Some(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntrinsicSize {
    MaxContent,
    MinContent,
    FitContent,
}

fn parse_overflow_keyword(token: &str) -> Option<Overflow> {
    Some(match token.trim().to_ascii_lowercase().as_str() {
        "visible" => Overflow::Visible,
        "hidden" => Overflow::Hidden,
        "clip" => Overflow::Clip,
        "scroll" => Overflow::Scroll,
        "auto" => Overflow::Auto,
        _ => return None,
    })
}

fn parse_intrinsic_size_keyword(token: &str) -> Option<IntrinsicSize> {
    let t = token.trim().to_ascii_lowercase();
    match t.as_str() {
        "max-content" => Some(IntrinsicSize::MaxContent),
        "min-content" => Some(IntrinsicSize::MinContent),
        "fit-content" => Some(IntrinsicSize::FitContent),
        _ => {
            let inner = strip_balanced_fn(&t, "fit-content")?;
            parse_length(inner.trim())?;
            Some(IntrinsicSize::FitContent)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderSide {
    Top,
    Right,
    Bottom,
    Left,
}

impl BorderSide {
    pub fn all() -> [BorderSide; 4] {
        [
            BorderSide::Top,
            BorderSide::Right,
            BorderSide::Bottom,
            BorderSide::Left,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderStyle {
    None,
    Hidden,
    Solid,
    Dashed,
    Dotted,
    Double,
    Groove,
    Ridge,
    Inset,
    Outset,
}

impl BorderStyle {
    pub fn is_none(self) -> bool {
        matches!(self, BorderStyle::None | BorderStyle::Hidden)
    }
}

fn parse_border_style_token(token: &str) -> Option<BorderStyle> {
    Some(match token.trim().to_ascii_lowercase().as_str() {
        "none" => BorderStyle::None,
        "hidden" => BorderStyle::Hidden,
        "solid" => BorderStyle::Solid,
        "dashed" => BorderStyle::Dashed,
        "dotted" => BorderStyle::Dotted,
        "double" => BorderStyle::Double,
        "groove" => BorderStyle::Groove,
        "ridge" => BorderStyle::Ridge,
        "inset" => BorderStyle::Inset,
        "outset" => BorderStyle::Outset,
        _ => return None,
    })
}

fn parse_border_width_token(
    token: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<f32> {
    let tl = token.trim().to_ascii_lowercase();
    match tl.as_str() {
        "thin" => Some(1.0),
        "medium" => Some(3.0),
        "thick" => Some(5.0),
        _ => parse_length(token).map(|len| ctx.len(&len, style, 0.0).max(0.0)),
    }
}

fn length_contains_percent(len: &Length) -> bool {
    match len {
        Length::Percent(_) => true,
        Length::Min(values) | Length::Max(values) => {
            values.iter().any(length_contains_percent)
        }
        Length::Clamp(min, val, max) => {
            length_contains_percent(min)
                || length_contains_percent(val)
                || length_contains_percent(max)
        }
        Length::Calc(terms) => terms.iter().any(|(_, l)| length_contains_percent(l)),
        _ => false,
    }
}

/// Parse an SVG `stroke-width` value into resolved px.
///
/// Accepts unitless numbers (as px), absolute/relative lengths resolved via
/// `ResolveCtx` (px/em/rem/pt and calc() through [`parse_length`]), and the
/// `thin`/`medium`/`thick` keywords (1/3/5 px). Percentages, negatives and
/// unknown values are rejected.
fn parse_stroke_width_value(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<f32> {
    let t = value.trim();
    if t.is_empty() {
        return None;
    }
    let tl = t.to_ascii_lowercase();
    match tl.as_str() {
        "thin" => return Some(1.0),
        "medium" => return Some(3.0),
        "thick" => return Some(5.0),
        _ => {}
    }
    if let Some(n) = parse_number(t) {
        if !n.is_finite() || n < 0.0 {
            return None;
        }
        return Some(n);
    }
    let len = parse_length(t)?;
    if length_contains_percent(&len) {
        return None;
    }
    let px = ctx.len(&len, style, 0.0);
    if !px.is_finite() || px < 0.0 {
        return None;
    }
    Some(px)
}

/// Syntax-only check for `@supports (stroke-width: ...)`.
fn stroke_width_syntax_valid(value: &str) -> bool {
    let t = value.trim();
    if t.is_empty() {
        return false;
    }
    let tl = t.to_ascii_lowercase();
    match tl.as_str() {
        "thin" | "medium" | "thick" => return true,
        _ => {}
    }
    if let Some(n) = parse_number(t) {
        return n.is_finite() && n >= 0.0;
    }
    let Some(len) = parse_length(t) else {
        return false;
    };
    if length_contains_percent(&len) {
        return false;
    }
    let px = resolve_length(
        &len,
        16.0,
        16.0,
        0.0,
        Viewport {
            width: 1280.0,
            height: 800.0,
        },
    );
    px.is_finite() && px >= 0.0
}

/// Parse a unitless number or length without an element context (used for
/// `@supports` validation and `@keyframes` declarations). `em`/`rem` are
/// approximated at 16px; percentages are rejected.
fn svg_length_syntax_px(token: &str, allow_negative: bool) -> Option<f32> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(n) = parse_number(t) {
        if n.is_finite() && (allow_negative || n >= 0.0) {
            return Some(n);
        }
        return None;
    }
    let len = parse_length(t)?;
    if length_contains_percent(&len) {
        return None;
    }
    let px = resolve_length(
        &len,
        16.0,
        16.0,
        0.0,
        Viewport {
            width: 1280.0,
            height: 800.0,
        },
    );
    if px.is_finite() && (allow_negative || px >= 0.0) {
        Some(px)
    } else {
        None
    }
}

fn stroke_dasharray_tokens(value: &str) -> Option<Vec<String>> {
    let mut tokens = Vec::new();
    for part in split_top_level_commas(value) {
        if part.trim().is_empty() {
            return None;
        }
        let part_tokens = split_value_tokens(part);
        if part_tokens.is_empty() {
            return None;
        }
        for tok in part_tokens {
            tokens.push(tok.trim().to_string());
        }
    }
    if tokens.is_empty() {
        None
    } else {
        Some(tokens)
    }
}

fn stroke_dasharray_syntax_valid(value: &str) -> bool {
    let Some(tokens) = stroke_dasharray_tokens(value) else {
        return false;
    };
    let mut positive = false;
    for tok in tokens {
        let Some(v) = svg_length_syntax_px(&tok, false) else {
            return false;
        };
        if v > 0.0 {
            positive = true;
        }
    }
    positive
}

fn parse_svg_non_negative_length(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<f32> {
    let t = value.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(n) = parse_number(t) {
        return if n.is_finite() && n >= 0.0 {
            Some(n)
        } else {
            None
        };
    }
    let len = parse_length(t)?;
    if length_contains_percent(&len) {
        return None;
    }
    let px = ctx.len(&len, style, 0.0);
    if px.is_finite() && px >= 0.0 {
        Some(px)
    } else {
        None
    }
}

fn parse_stroke_dasharray_value(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<Vec<f32>> {
    let tokens = stroke_dasharray_tokens(value)?;
    let mut out = Vec::with_capacity(tokens.len());
    for tok in tokens {
        out.push(parse_svg_non_negative_length(&tok, style, ctx)?);
    }
    if !out.iter().any(|v| *v > 0.0) {
        return None;
    }
    Some(out)
}

fn parse_stroke_dashoffset_value(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<f32> {
    let t = value.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(n) = parse_number(t) {
        return if n.is_finite() { Some(n) } else { None };
    }
    let len = parse_length(t)?;
    if length_contains_percent(&len) {
        return None;
    }
    let px = ctx.len(&len, style, 0.0);
    if px.is_finite() {
        Some(px)
    } else {
        None
    }
}

fn parse_shadow_length_px(
    token: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<f32> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    let len = parse_length(t)?;
    if length_contains_percent(&len) {
        return None;
    }
    let px = ctx.len(&len, style, 0.0);
    if px.is_finite() {
        Some(px)
    } else {
        None
    }
}

/// Parse one shadow's tokens into `(lengths, inset, color)`.
///
/// `inset` is only accepted for box-shadow. Colors may appear anywhere in the
/// token list (start, middle, or end); without a color, `None` is returned and
/// callers substitute the element's computed `color` (currentColor).
fn parse_shadow_tokens(
    text: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
    allow_inset: bool,
) -> Option<(Vec<f32>, bool, Option<Color>)> {
    let tokens = split_value_tokens(text);
    if tokens.is_empty() {
        return None;
    }
    let mut lengths: Vec<f32> = Vec::new();
    let mut inset = false;
    let mut color: Option<Color> = None;
    for token in tokens {
        let t = token.trim();
        if t.is_empty() {
            return None;
        }
        if allow_inset && t.eq_ignore_ascii_case("inset") {
            if inset {
                return None;
            }
            inset = true;
            continue;
        }
        if color.is_none() {
            if let Some(c) = resolve_color_value(t, style) {
                color = Some(c);
                continue;
            }
        }
        if lengths.len() >= 4 {
            return None;
        }
        let px = parse_shadow_length_px(t, style, ctx)?;
        lengths.push(px);
    }
    Some((lengths, inset, color))
}

fn parse_box_shadow_list(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<Vec<BoxShadow>> {
    let mut out = Vec::new();
    for part in split_top_level_commas(value) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((lengths, inset, color)) = parse_shadow_tokens(part, style, ctx, true) else {
            continue;
        };
        if !(2..=4).contains(&lengths.len()) {
            continue;
        }
        out.push(BoxShadow {
            offset_x: lengths[0],
            offset_y: lengths[1],
            blur: lengths.get(2).copied().unwrap_or(0.0).max(0.0),
            spread: lengths.get(3).copied().unwrap_or(0.0),
            color: color.unwrap_or(style.color),
            inset,
        });
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_text_shadow_list(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<Vec<TextShadow>> {
    let mut out = Vec::new();
    for part in split_top_level_commas(value) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((lengths, _inset, color)) = parse_shadow_tokens(part, style, ctx, false) else {
            continue;
        };
        if !(2..=3).contains(&lengths.len()) {
            continue;
        }
        out.push(TextShadow {
            offset_x: lengths[0],
            offset_y: lengths[1],
            blur: lengths.get(2).copied().unwrap_or(0.0).max(0.0),
            color: color.unwrap_or(style.color),
        });
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_drop_shadow_inner(
    inner: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<TextShadow> {
    let (lengths, _inset, color) = parse_shadow_tokens(inner, style, ctx, false)?;
    if !(2..=3).contains(&lengths.len()) {
        return None;
    }
    Some(TextShadow {
        offset_x: lengths[0],
        offset_y: lengths[1],
        blur: lengths.get(2).copied().unwrap_or(0.0).max(0.0),
        color: color.unwrap_or(style.color),
    })
}

fn parse_filter_amount(token: &str) -> Option<f32> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    let v = if let Some(p) = t.strip_suffix('%') {
        parse_number(p)? / 100.0
    } else {
        parse_number(t)?
    };
    if v.is_finite() && v >= 0.0 {
        Some(v)
    } else {
        None
    }
}

/// Parse every function in a `filter` list, preserving order.
fn parse_filter_functions(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<Vec<FilterFunction>> {
    let v = value.trim();
    if v.is_empty() {
        return None;
    }
    if v.eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let funcs = split_transform_functions(v)?;
    let mut out = Vec::new();
    for func in funcs {
        let open = func.find('(')?;
        let name = func[..open].trim();
        if name.is_empty() {
            return None;
        }
        let lname = name.to_ascii_lowercase();
        let inner = strip_balanced_fn(func, name)?;
        let inner_t = inner.trim();
        let parsed = match lname.as_str() {
            "drop-shadow" => {
                FilterFunction::DropShadow(parse_drop_shadow_inner(inner, style, ctx)?)
            }
            "blur" => {
                let len = parse_length(inner_t)?;
                if length_contains_percent(&len) {
                    return None;
                }
                let px = ctx.len(&len, style, 0.0);
                if !px.is_finite() || px < 0.0 {
                    return None;
                }
                FilterFunction::Blur(px)
            }
            "brightness" => FilterFunction::Brightness(parse_filter_amount(inner_t)?),
            "contrast" => FilterFunction::Contrast(parse_filter_amount(inner_t)?),
            "grayscale" => FilterFunction::Grayscale(parse_filter_amount(inner_t)?),
            "hue-rotate" => FilterFunction::HueRotate(parse_rotate_angle_deg(inner_t)?),
            "invert" => FilterFunction::Invert(parse_filter_amount(inner_t)?),
            "opacity" => FilterFunction::Opacity(parse_filter_amount(inner_t)?),
            "saturate" => FilterFunction::Saturate(parse_filter_amount(inner_t)?),
            "sepia" => FilterFunction::Sepia(parse_filter_amount(inner_t)?),
            "url" => {
                let u = inner_t
                    .trim()
                    .trim_matches(|c| c == '"' || c == '\'')
                    .trim()
                    .to_string();
                if u.is_empty() {
                    return None;
                }
                FilterFunction::Url(u)
            }
            _ => return None,
        };
        out.push(parsed);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Parse a `filter`/`-webkit-filter` value.
///
/// Returns `None` for an invalid filter (caller keeps the previous value),
/// `Some(None)` for a valid filter without any drop-shadow (e.g. `none` or
/// `blur(2px)`), and `Some(Some(shadow))` using the first valid `drop-shadow`.
fn parse_filter_drop_shadow(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<Option<TextShadow>> {
    let funcs = parse_filter_functions(value, style, ctx)?;
    let drop_shadow = funcs.iter().find_map(|f| match f {
        FilterFunction::DropShadow(shadow) => Some(*shadow),
        _ => None,
    });
    Some(drop_shadow)
}

fn box_shadow_syntax_valid(value: &str) -> bool {
    let style = ComputedStyle::initial();
    let parent = ComputedStyle::initial();
    let ctx = ResolveCtx {
        parent: &parent,
        root_font_size: 16.0,
        vp: Viewport {
            width: 1280.0,
            height: 800.0,
        },
        el: None,
    };
    parse_box_shadow_list(value, &style, &ctx).is_some()
}

fn text_shadow_syntax_valid(value: &str) -> bool {
    let style = ComputedStyle::initial();
    let parent = ComputedStyle::initial();
    let ctx = ResolveCtx {
        parent: &parent,
        root_font_size: 16.0,
        vp: Viewport {
            width: 1280.0,
            height: 800.0,
        },
        el: None,
    };
    parse_text_shadow_list(value, &style, &ctx).is_some()
}

fn filter_syntax_valid(value: &str) -> bool {
    let style = ComputedStyle::initial();
    let parent = ComputedStyle::initial();
    let ctx = ResolveCtx {
        parent: &parent,
        root_font_size: 16.0,
        vp: Viewport {
            width: 1280.0,
            height: 800.0,
        },
        el: None,
    };
    parse_filter_drop_shadow(value, &style, &ctx).is_some()
}

fn drop_shadow_syntax_valid(value: &str) -> bool {
    let style = ComputedStyle::initial();
    let parent = ComputedStyle::initial();
    let ctx = ResolveCtx {
        parent: &parent,
        root_font_size: 16.0,
        vp: Viewport {
            width: 1280.0,
            height: 800.0,
        },
        el: None,
    };
    let v = value.trim();
    let inner = strip_fn(v, "drop-shadow").unwrap_or(v);
    parse_drop_shadow_inner(inner, &style, &ctx).is_some()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListStyleType {
    Disc,
    Circle,
    Square,
    Decimal,
    LowerAlpha,
    UpperAlpha,
    LowerRoman,
    UpperRoman,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BackgroundSize {
    Auto,
    Cover,
    Contain,
    /// Percentage size `(width_pct, height_pct)` (e.g. `300% 100%`).
    Percent(f32, f32),
    Explicit(f32, f32),
}

impl Default for BackgroundSize {
    fn default() -> Self {
        Self::Auto
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundRepeat {
    Repeat,
    RepeatX,
    RepeatY,
    NoRepeat,
}

impl Default for BackgroundRepeat {
    fn default() -> Self {
        Self::Repeat
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BackgroundImage {
    None,
    Url(String),
    Gradient(Gradient),
}

impl Default for BackgroundImage {
    fn default() -> Self {
        BackgroundImage::None
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundLayer {
    pub image: BackgroundImage,
    pub size: BackgroundSize,
    pub repeat: BackgroundRepeat,
    pub position: (Length, Length),
}

#[derive(Debug, Clone, Default)]
struct BackgroundLists {
    images: Option<Vec<BackgroundImage>>,
    sizes: Option<Vec<BackgroundSize>>,
    repeats: Option<Vec<BackgroundRepeat>>,
    positions: Option<Vec<(Length, Length)>>,
}

fn parse_list_style_type(token: &str) -> Option<ListStyleType> {
    Some(match token.trim().to_ascii_lowercase().as_str() {
        "disc" => ListStyleType::Disc,
        "circle" => ListStyleType::Circle,
        "square" => ListStyleType::Square,
        "decimal" | "decimal-leading-zero" => ListStyleType::Decimal,
        "lower-alpha" | "lower-latin" => ListStyleType::LowerAlpha,
        "upper-alpha" | "upper-latin" => ListStyleType::UpperAlpha,
        "lower-roman" => ListStyleType::LowerRoman,
        "upper-roman" => ListStyleType::UpperRoman,
        "none" => ListStyleType::None,
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexDirection {
    Row,
    RowReverse,
    Column,
    ColumnReverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexWrap {
    NoWrap,
    Wrap,
    WrapReverse,
}

impl Default for FlexWrap {
    fn default() -> Self {
        FlexWrap::NoWrap
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JustifyContent {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignItems {
    Stretch,
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextTransform {
    None,
    Uppercase,
    Lowercase,
    Capitalize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combinator {
    Descendant,
    Child,
    AdjacentSibling,
    GeneralSibling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttrOp {
    Exists,
    Equals,
    Includes,
    DashMatch,
    Prefix,
    Suffix,
    Substring,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttrSelector {
    pub name: String,
    pub op: AttrOp,
    pub value: String,
    pub case_insensitive: bool,
}

/// A relative selector as accepted by `:has(...)`: optionally starts with a
/// combinator (default descendant), followed by a complex selector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativeSelector {
    pub leading: Combinator,
    pub selector: Selector,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PseudoClass {
    Root,
    FirstChild,
    LastChild,
    OnlyChild,
    NthChild(i32, i32),
    NthLastChild(i32, i32),
    /// `:nth-child(An+B of S)`.
    NthChildOf(i32, i32, Vec<Selector>),
    /// `:nth-last-child(An+B of S)`.
    NthLastChildOf(i32, i32, Vec<Selector>),
    FirstOfType,
    LastOfType,
    OnlyOfType,
    NthOfType(i32, i32),
    NthLastOfType(i32, i32),
    Empty,
    Not(Vec<Selector>),
    Is(Vec<Selector>),
    Where(Vec<Selector>),
    /// `:has(relative-selector-list)`.
    Has(Vec<RelativeSelector>),
    Link,
    AnyLink,
    Checked,
    Disabled,
    Enabled,
    Required,
    Optional,
    Valid,
    Invalid,
    InRange,
    OutOfRange,
    /// `:lang(en, "en-US")` with inherited `lang`/`xml:lang` lookup.
    Lang(Vec<String>),
    /// `:dir(ltr)` (true) or `:dir(rtl)` (false).
    Dir(bool),
    ReadOnly,
    ReadWrite,
    PlaceholderShown,
    Indeterminate,
    Hover,
    Focus,
    FocusWithin,
    FocusVisible,
    Active,
    Target,
    Open,
    /// Unsupported pseudo-classes never match but do not invalidate the selector.
    Never,
}

impl PseudoClass {
    fn specificity(&self) -> Specificity {
        let one_class = Specificity {
            ids: 0,
            classes: 1,
            tags: 0,
        };
        match self {
            PseudoClass::Where(_) => Specificity::default(),
            PseudoClass::Is(list) | PseudoClass::Not(list) => list
                .iter()
                .map(|s| s.specificity())
                .max_by(|a, b| a.cmp(b))
                .unwrap_or_default(),
            PseudoClass::Has(list) => list
                .iter()
                .map(|r| r.selector.specificity())
                .max_by(|a, b| a.cmp(b))
                .unwrap_or_default(),
            PseudoClass::NthChildOf(_, _, list)
            | PseudoClass::NthLastChildOf(_, _, list) => {
                let arg = list
                    .iter()
                    .map(|s| s.specificity())
                    .max_by(|a, b| a.cmp(b))
                    .unwrap_or_default();
                one_class.add(arg)
            }
            _ => one_class,
        }
    }
}

/// One compound selector such as `div.card#hero[data-x]:first-child`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compound {
    pub tag: Option<String>,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub ids: Vec<String>,
    pub attrs: Vec<AttrSelector>,
    pub pseudos: Vec<PseudoClass>,
}

impl Compound {
    fn empty() -> Compound {
        Compound {
            tag: None,
            id: None,
            classes: Vec::new(),
            ids: Vec::new(),
            attrs: Vec::new(),
            pseudos: Vec::new(),
        }
    }

    fn matches_element(&self, el: &Element, ancestors: &[&Element]) -> bool {
        if let Some(tag) = &self.tag {
            if !el.name.eq_ignore_ascii_case(tag) {
                return false;
            }
        }
        if !self.ids.is_empty() {
            let id = el.attr("id").unwrap_or("");
            if self.ids.iter().any(|wanted| wanted != id) {
                return false;
            }
        } else if let Some(id) = &self.id {
            if el.attr("id") != Some(id.as_str()) {
                return false;
            }
        }
        if !self.classes.is_empty() {
            let classes = el.attr("class").unwrap_or("");
            for wanted in &self.classes {
                if !classes.split_whitespace().any(|c| c == wanted) {
                    return false;
                }
            }
        }
        for attr in &self.attrs {
            if !attr_matches(attr, el) {
                return false;
            }
        }
        for pseudo in &self.pseudos {
            if !pseudo_class_matches(pseudo, el, ancestors) {
                return false;
            }
        }
        true
    }

    fn specificity(&self) -> Specificity {
        let mut score = Specificity {
            ids: self.ids.len().max(if self.id.is_some() { 1 } else { 0 }) as u32,
            classes: (self.classes.len() + self.attrs.len()) as u32,
            tags: if self.tag.is_some() { 1 } else { 0 },
        };
        for pseudo in &self.pseudos {
            score = score.add(pseudo.specificity());
        }
        score
    }
}

fn attr_lookup<'a>(el: &'a Element, name: &str) -> Option<Option<&'a str>> {
    el.attrs
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_deref())
}

fn attr_present(el: &Element, name: &str) -> bool {
    attr_lookup(el, name).is_some()
}

fn attr_matches(sel: &AttrSelector, el: &Element) -> bool {
    let Some(raw_opt) = attr_lookup(el, &sel.name) else {
        return false;
    };
    if sel.op == AttrOp::Exists {
        return true;
    }
    let raw = raw_opt.unwrap_or("");
    if sel.case_insensitive {
        let hay = raw.to_ascii_lowercase();
        let needle = sel.value.to_ascii_lowercase();
        attr_op_matches(sel.op, &hay, &needle)
    } else {
        attr_op_matches(sel.op, raw, &sel.value)
    }
}

fn attr_op_matches(op: AttrOp, hay: &str, needle: &str) -> bool {
    match op {
        AttrOp::Exists => true,
        AttrOp::Equals => hay == needle,
        AttrOp::Includes => {
            !needle.is_empty() && hay.split_whitespace().any(|part| part == needle)
        }
        AttrOp::DashMatch => {
            hay == needle
                || (hay.len() > needle.len()
                    && hay.starts_with(needle)
                    && hay.as_bytes().get(needle.len()) == Some(&b'-'))
        }
        AttrOp::Prefix => !needle.is_empty() && hay.starts_with(needle),
        AttrOp::Suffix => !needle.is_empty() && hay.ends_with(needle),
        AttrOp::Substring => !needle.is_empty() && hay.contains(needle),
    }
}

fn pseudo_element_legacy_name(name: &str) -> bool {
    matches!(
        name,
        "before"
            | "after"
            | "first-line"
            | "first-letter"
            | "selection"
            | "placeholder"
            | "marker"
            | "backdrop"
            | "file-selector-button"
            | "cue"
            | "grammar-error"
            | "spelling-error"
            | "target-text"
            | "highlight"
            | "part"
            | "slotted"
    )
}

fn parse_nth(args: &str) -> Option<(i32, i32)> {
    let compact: String = args
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    if compact.is_empty() {
        return None;
    }
    if compact == "odd" {
        return Some((2, 1));
    }
    if compact == "even" {
        return Some((2, 0));
    }
    if let Ok(b) = compact.parse::<i32>() {
        return Some((0, b));
    }
    let (before_n, after_n) = compact.split_once('n')?;
    let a = match before_n {
        "" | "+" => 1,
        "-" => -1,
        other => other.parse::<i32>().ok()?,
    };
    let mut after = after_n;
    if after.is_empty() {
        return Some((a, 0));
    }
    let sign = match after.as_bytes()[0] {
        b'+' => {
            after = &after[1..];
            1
        }
        b'-' => {
            after = &after[1..];
            -1
        }
        _ => return None,
    };
    if after.is_empty() {
        return None;
    }
    let b = after.parse::<i32>().ok()?;
    Some((a, sign * b))
}

/// Maximum nesting depth for selector lists inside functional pseudo-classes
/// (`:is()`, `:where()`, `:not()`, `:has()`, `nth-* of ...`). Selectors nested
/// deeper fail to parse (or are dropped by forgiving lists) instead of
/// recursing without bound.
const MAX_SELECTOR_NESTING: usize = 32;

/// Maximum number of compound selectors (combinator-separated parts) in one
/// selector. Bounds matching recursion over selector parts and keeps matching
/// stack depth finite for pathological selectors.
const MAX_SELECTOR_PARTS: usize = 256;

/// Parse `An+B [of S]` for `:nth-child()` / `:nth-last-child()`.
fn parse_nth_with_of(
    args: &str,
    depth: usize,
) -> Option<(i32, i32, Option<Vec<Selector>>)> {
    let trimmed = args.trim();
    if let Some(parts) = split_top_level_keyword(trimmed, "of") {
        if parts.len() >= 2 {
            let nth_part = parts[0].trim();
            let sel_part = parts[1..].join(" of ");
            let sel_part = sel_part.trim();
            if sel_part.is_empty() {
                return None;
            }
            let (a, b) = parse_nth(nth_part)?;
            let list = parse_pseudo_selector_list(sel_part, false, depth + 1)?;
            if list.is_empty() {
                return None;
            }
            return Some((a, b, Some(list)));
        }
    }
    let (a, b) = parse_nth(trimmed)?;
    Some((a, b, None))
}

fn parse_lang_ranges(args: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for part in split_top_level_commas(args) {
        let t = part.trim();
        if t.is_empty() {
            return None;
        }
        let t = if t.len() >= 2
            && ((t.starts_with('"') && t.ends_with('"'))
                || (t.starts_with('\'') && t.ends_with('\'')))
        {
            &t[1..t.len() - 1]
        } else {
            t
        };
        if t.is_empty() || t.chars().any(|c| c.is_whitespace()) {
            return None;
        }
        out.push(t.to_ascii_lowercase());
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_relative_selector(text: &str, depth: usize) -> Option<RelativeSelector> {
    let mut t = text.trim();
    if t.is_empty() {
        return None;
    }
    let leading = match t.chars().next()? {
        '>' => {
            t = &t[1..];
            Combinator::Child
        }
        '+' => {
            t = &t[1..];
            Combinator::AdjacentSibling
        }
        '~' => {
            t = &t[1..];
            Combinator::GeneralSibling
        }
        _ => Combinator::Descendant,
    };
    let t = t.trim();
    if t.is_empty() {
        return None;
    }
    let selector = parse_selector_text(t, depth)?;
    if selector.pseudo != Pseudo::None {
        return None;
    }
    Some(RelativeSelector { leading, selector })
}

fn parse_relative_selector_list(
    text: &str,
    forgiving: bool,
    depth: usize,
) -> Option<Vec<RelativeSelector>> {
    let mut list = Vec::new();
    for part in split_top_level_commas(text) {
        let part = part.trim();
        if part.is_empty() {
            if forgiving {
                continue;
            }
            return None;
        }
        match parse_relative_selector(part, depth) {
            Some(rel) => list.push(rel),
            None => {
                if !forgiving {
                    return None;
                }
            }
        }
    }
    Some(list)
}

fn nth_matches(a: i32, b: i32, position: usize) -> bool {
    if position == 0 {
        return false;
    }
    let n = position as i64;
    let a = a as i64;
    let b = b as i64;
    if a == 0 {
        n == b
    } else if a > 0 {
        n >= b && (n - b) % a == 0
    } else {
        n <= b && (b - n) % (-a) == 0
    }
}

fn sibling_position(
    el: &Element,
    ancestors: &[&Element],
    same_type: bool,
) -> Option<(usize, usize)> {
    let Some(parent) = ancestors.last() else {
        return Some((1, 1));
    };
    let mut count = 0usize;
    let mut found = None;
    for node in &parent.children {
        if let Node::Element(sib) = node {
            if same_type && !sib.name.eq_ignore_ascii_case(&el.name) {
                continue;
            }
            count += 1;
            if std::ptr::eq(sib, el) {
                found = Some(count);
            }
        }
    }
    found.map(|i| (i, count))
}

fn previous_element_sibling<'a>(el: &Element, ancestors: &[&'a Element]) -> Option<&'a Element> {
    let parent = ancestors.last()?;
    let mut prev: Option<&Element> = None;
    for node in &parent.children {
        if let Node::Element(sib) = node {
            if std::ptr::eq(sib, el) {
                return prev;
            }
            prev = Some(sib);
        }
    }
    None
}

fn element_is_in_parent(el: &Element, ancestors: &[&Element]) -> bool {
    let Some(parent) = ancestors.last() else {
        return false;
    };
    parent
        .children
        .iter()
        .any(|n| matches!(n, Node::Element(sib) if std::ptr::eq(sib, el)))
}

fn is_form_control(el: &Element) -> bool {
    matches!(
        el.name.to_ascii_lowercase().as_str(),
        "button" | "input" | "select" | "textarea" | "option" | "optgroup" | "fieldset"
    )
}

fn nth_of_sibling_matches(
    el: &Element,
    ancestors: &[&Element],
    a: i32,
    b: i32,
    selectors: &[Selector],
    from_last: bool,
) -> bool {
    let parent = ancestors.last().copied();
    let matches_list =
        |sib: &Element| selectors.iter().any(|sel| sel.matches_internal(sib, ancestors));
    let (position, total) = match parent {
        Some(p) => {
            let mut pos = 0usize;
            let mut total = 0usize;
            let mut found = None;
            for node in &p.children {
                if let Node::Element(sib) = node {
                    if matches_list(sib) {
                        total += 1;
                        if std::ptr::eq(sib, el) {
                            pos = total;
                            found = Some(());
                        }
                    }
                }
            }
            if found.is_none() {
                return false;
            }
            (pos, total)
        }
        None => {
            if !matches_list(el) {
                return false;
            }
            (1usize, 1usize)
        }
    };
    let pos = if from_last { total + 1 - position } else { position };
    nth_matches(a, b, pos)
}

fn element_lang<'a>(el: &'a Element, ancestors: &[&'a Element]) -> Option<&'a str> {
    let check = |node: &'a Element| -> Option<Option<&'a str>> {
        if let Some(v) = attr_lookup(node, "lang") {
            return Some(v);
        }
        attr_lookup(node, "xml:lang")
    };
    for node in std::iter::once(el).chain(ancestors.iter().rev().copied()) {
        if let Some(v) = check(node) {
            return v.map(|s| s.trim()).filter(|s| !s.is_empty());
        }
    }
    None
}

fn lang_range_matches(lang: &str, range: &str) -> bool {
    let lang = lang.to_ascii_lowercase();
    let range = range.to_ascii_lowercase();
    if range == "*" {
        return true;
    }
    if let Some(suffix) = range.strip_prefix('*') {
        return suffix.is_empty() || lang.ends_with(suffix);
    }
    lang == range
        || (lang.len() > range.len()
            && lang.starts_with(&range)
            && lang.as_bytes().get(range.len()) == Some(&b'-'))
}

/// Nearest `dir` attribute (self first) as LTR = true / RTL = false.
fn element_is_ltr(el: &Element, ancestors: &[&Element]) -> bool {
    for node in std::iter::once(el).chain(ancestors.iter().rev().copied()) {
        if let Some(v) = attr_lookup(node, "dir") {
            let d = v.unwrap_or("").trim().to_ascii_lowercase();
            match d.as_str() {
                "rtl" => return false,
                "ltr" | "auto" => return true,
                _ => {}
            }
        }
    }
    true
}

fn is_read_write(el: &Element, ancestors: &[&Element]) -> bool {
    let tag = el.name.to_ascii_lowercase();
    let disabled = attr_present(el, "disabled");
    match tag.as_str() {
        "input" => {
            if disabled || attr_present(el, "readonly") {
                return false;
            }
            let ty = el.attr("type").unwrap_or("text").trim().to_ascii_lowercase();
            matches!(
                ty.as_str(),
                "text"
                    | ""
                    | "search"
                    | "url"
                    | "tel"
                    | "email"
                    | "password"
                    | "number"
                    | "date"
                    | "time"
                    | "datetime-local"
                    | "month"
                    | "week"
            )
        }
        "textarea" => !disabled && !attr_present(el, "readonly"),
        _ => {
            for node in std::iter::once(el).chain(ancestors.iter().rev().copied()) {
                if let Some(v) = attr_lookup(node, "contenteditable") {
                    return v.map_or(true, |s| {
                        let t = s.trim();
                        t.is_empty()
                            || t.eq_ignore_ascii_case("true")
                            || t.eq_ignore_ascii_case("plaintext-only")
                    });
                }
            }
            false
        }
    }
}

fn placeholder_is_shown(el: &Element) -> bool {
    let tag = el.name.to_ascii_lowercase();
    if !matches!(tag.as_str(), "input" | "textarea") {
        return false;
    }
    match attr_lookup(el, "placeholder") {
        Some(Some(v)) if !v.is_empty() => {}
        _ => return false,
    }
    if tag == "textarea" {
        return el.text_content().is_empty();
    }
    let ty = el.attr("type").unwrap_or("text").trim().to_ascii_lowercase();
    if !matches!(
        ty.as_str(),
        "" | "text" | "search" | "url" | "tel" | "email" | "password"
    ) {
        return false;
    }
    el.attr("value").unwrap_or("").is_empty()
}

pub(crate) fn element_is_disabled(el: &Element, ancestors: &[&Element]) -> bool {
    if !is_form_control(el) {
        return false;
    }
    if attr_present(el, "disabled") {
        return true;
    }
    let tag = el.name.to_ascii_lowercase();
    if tag == "option" {
        if let Some(parent) = ancestors.last() {
            if parent.name.eq_ignore_ascii_case("optgroup") && attr_present(parent, "disabled") {
                return true;
            }
        }
    }
    for (idx, node) in ancestors.iter().enumerate().rev() {
        if node.name.eq_ignore_ascii_case("fieldset") && attr_present(node, "disabled") {
            let first_legend = node.children.iter().find_map(|n| match n {
                Node::Element(e) if e.name.eq_ignore_ascii_case("legend") => Some(e),
                _ => None,
            });
            if let Some(legend) = first_legend {
                if std::ptr::eq(el, legend)
                    || ancestors[idx + 1..]
                        .iter()
                        .any(|a| std::ptr::eq(*a, legend))
                {
                    continue;
                }
            }
            return true;
        }
    }
    false
}

/// Maximum DOM descendant depth traversed while matching `:has()` or other
/// descendant-search pseudo-classes. Keeps deep documents from overflowing the
/// stack and bounds total work; descendants past this depth do not match.
const MAX_HAS_MATCH_DEPTH: usize = 256;

fn any_descendant_matches<F: Fn(&Element) -> bool>(el: &Element, pred: &F) -> bool {
    let mut stack: Vec<(&Element, usize)> = Vec::new();
    for node in el.children.iter().rev() {
        if let Node::Element(child) = node {
            stack.push((child, 1));
        }
    }
    while let Some((node, depth)) = stack.pop() {
        if pred(node) {
            return true;
        }
        if depth >= MAX_HAS_MATCH_DEPTH {
            continue;
        }
        for child in node.children.iter().rev() {
            if let Node::Element(child_el) = child {
                stack.push((child_el, depth + 1));
            }
        }
    }
    false
}

fn input_indeterminate(el: &Element, ancestors: &[&Element]) -> bool {
    let tag = el.name.to_ascii_lowercase();
    if tag == "progress" {
        return el
            .attr("value")
            .map_or(true, |v| v.trim().is_empty() || parse_number(v).is_none());
    }
    if tag != "input" {
        return false;
    }
    let ty = el.attr("type").unwrap_or("text").trim().to_ascii_lowercase();
    match ty.as_str() {
        "checkbox" => attr_present(el, "indeterminate"),
        "radio" => {
            let name = el.attr("name").unwrap_or("");
            if name.is_empty() {
                return !attr_present(el, "checked");
            }
            let root = ancestors.first().copied().unwrap_or(el);
            let group_checked = |cand: &Element| {
                if !cand.name.eq_ignore_ascii_case("input") {
                    return false;
                }
                let ct = cand.attr("type").unwrap_or("text").trim();
                ct.eq_ignore_ascii_case("radio")
                    && cand.attr("name") == Some(name)
                    && attr_present(cand, "checked")
            };
            if group_checked(el) {
                return false;
            }
            !any_descendant_matches(root, &group_checked)
        }
        _ => false,
    }
}

fn pseudo_class_matches(pc: &PseudoClass, el: &Element, ancestors: &[&Element]) -> bool {
    match pc {
        PseudoClass::Root => ancestors.is_empty(),
        PseudoClass::FirstChild => {
            sibling_position(el, ancestors, false).map_or(false, |(i, _)| i == 1)
        }
        PseudoClass::LastChild => {
            sibling_position(el, ancestors, false).map_or(false, |(i, n)| i == n)
        }
        PseudoClass::OnlyChild => {
            sibling_position(el, ancestors, false).map_or(false, |(i, n)| i == 1 && n == 1)
        }
        PseudoClass::NthChild(a, b) => {
            sibling_position(el, ancestors, false).map_or(false, |(i, _)| nth_matches(*a, *b, i))
        }
        PseudoClass::NthLastChild(a, b) => sibling_position(el, ancestors, false)
            .map_or(false, |(i, n)| nth_matches(*a, *b, n + 1 - i)),
        PseudoClass::NthChildOf(a, b, list) => {
            nth_of_sibling_matches(el, ancestors, *a, *b, list, false)
        }
        PseudoClass::NthLastChildOf(a, b, list) => {
            nth_of_sibling_matches(el, ancestors, *a, *b, list, true)
        }
        PseudoClass::FirstOfType => {
            sibling_position(el, ancestors, true).map_or(false, |(i, _)| i == 1)
        }
        PseudoClass::LastOfType => {
            sibling_position(el, ancestors, true).map_or(false, |(i, n)| i == n)
        }
        PseudoClass::OnlyOfType => {
            sibling_position(el, ancestors, true).map_or(false, |(i, n)| i == 1 && n == 1)
        }
        PseudoClass::NthOfType(a, b) => {
            sibling_position(el, ancestors, true).map_or(false, |(i, _)| nth_matches(*a, *b, i))
        }
        PseudoClass::NthLastOfType(a, b) => sibling_position(el, ancestors, true)
            .map_or(false, |(i, n)| nth_matches(*a, *b, n + 1 - i)),
        PseudoClass::Empty => !el.children.iter().any(|n| match n {
            Node::Element(_) => true,
            Node::Text(t) => !t.is_empty(),
        }),
        PseudoClass::Not(list) => !list
            .iter()
            .any(|s| s.matches_internal(el, ancestors)),
        PseudoClass::Is(list) | PseudoClass::Where(list) => list
            .iter()
            .any(|s| s.matches_internal(el, ancestors)),
        PseudoClass::Has(list) => list.iter().any(|rel| rel.matches_anchor(el, ancestors)),
        PseudoClass::Link | PseudoClass::AnyLink => {
            matches!(el.name.to_ascii_lowercase().as_str(), "a" | "area")
                && attr_present(el, "href")
        }
        PseudoClass::Checked => {
            (el.name.eq_ignore_ascii_case("input") && attr_present(el, "checked"))
                || (el.name.eq_ignore_ascii_case("option") && attr_present(el, "selected"))
        }
        PseudoClass::Disabled => element_is_disabled(el, ancestors),
        PseudoClass::Enabled => is_form_control(el) && !element_is_disabled(el, ancestors),
        PseudoClass::Required => {
            crate::validation::required_applicable(el) && attr_present(el, "required")
        }
        PseudoClass::Optional => {
            crate::validation::required_applicable(el) && !attr_present(el, "required")
        }
        PseudoClass::Valid | PseudoClass::Invalid => {
            let root = ancestors.first().copied().unwrap_or(el);
            let ctx = crate::validation::ValidationContext {
                disabled: element_is_disabled(el, ancestors),
                radio_group_checked: crate::validation::radio_group_checked(el, root),
                custom_error: false,
            };
            let result = crate::validation::validate_element(el, &ctx);
            if !result.will_validate {
                false
            } else if matches!(pc, PseudoClass::Valid) {
                result.validity.valid()
            } else {
                !result.validity.valid()
            }
        }
        PseudoClass::InRange | PseudoClass::OutOfRange => {
            let state = crate::validation::range_state(el);
            if !state.has_limits {
                false
            } else if matches!(pc, PseudoClass::InRange) {
                state.in_range
            } else {
                state.out_of_range
            }
        }
        PseudoClass::Lang(ranges) => match element_lang(el, ancestors) {
            Some(lang) => ranges.iter().any(|r| lang_range_matches(lang, r)),
            None => false,
        },
        PseudoClass::Dir(want_ltr) => element_is_ltr(el, ancestors) == *want_ltr,
        PseudoClass::ReadOnly => !is_read_write(el, ancestors),
        PseudoClass::ReadWrite => is_read_write(el, ancestors),
        PseudoClass::PlaceholderShown => placeholder_is_shown(el),
        PseudoClass::Indeterminate => input_indeterminate(el, ancestors),
        PseudoClass::Hover => attr_present(el, "data-foren-hovered"),
        PseudoClass::Focus => attr_present(el, "data-foren-focused"),
        PseudoClass::FocusWithin => attr_present(el, "data-foren-focus-within"),
        PseudoClass::FocusVisible => attr_present(el, "data-foren-focus-visible"),
        PseudoClass::Active => attr_present(el, "data-foren-active"),
        PseudoClass::Target => attr_present(el, "data-foren-target"),
        PseudoClass::Open => matches!(el.name.as_str(), "details" | "dialog") && attr_present(el, "open"),
        PseudoClass::Never => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Specificity {
    pub ids: u32,
    pub classes: u32,
    pub tags: u32,
}

impl Specificity {
    pub fn add(self, other: Specificity) -> Specificity {
        Specificity {
            ids: self.ids + other.ids,
            classes: self.classes + other.classes,
            tags: self.tags + other.tags,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pseudo {
    None,
    Before,
    After,
}

/// A complex selector: compounds joined by combinators, plus an optional
/// trailing pseudo-element (`::before` / `::after`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selector {
    pub parts: Vec<Compound>,
    pub pseudo: Pseudo,
    /// `combinators[i]` joins `parts[i]` and `parts[i + 1]`.
    pub combinators: Vec<Combinator>,
}

fn strip_self<'a, 'b>(el: &'a Element, ancestors: &'b [&'b Element]) -> &'b [&'b Element] {
    if let Some(last) = ancestors.last() {
        if std::ptr::eq(*last, el) {
            return &ancestors[..ancestors.len() - 1];
        }
    }
    ancestors
}

#[derive(Clone)]
struct SP<'a> {
    c: &'a [char],
    i: usize,
    depth: usize,
}

impl<'a> SP<'a> {
    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.c.get(self.i + n).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.c.get(self.i).copied()?;
        self.i += 1;
        Some(ch)
    }

    fn eof(&self) -> bool {
        self.i >= self.c.len()
    }

    fn skip_ws(&mut self) -> bool {
        let start = self.i;
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.i += 1;
            } else {
                break;
            }
        }
        self.i > start
    }

    fn starts_ident(&self) -> bool {
        match self.peek() {
            Some('\\') => true,
            Some(ch) => is_ident_char(ch, true),
            None => false,
        }
    }

    fn parse_escape(&mut self) -> Option<char> {
        let ch = self.peek()?;
        if ch.is_ascii_hexdigit() {
            let mut hex = String::new();
            for _ in 0..6 {
                if let Some(h) = self.peek() {
                    if h.is_ascii_hexdigit() {
                        hex.push(h);
                        self.i += 1;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            if let Some(ws) = self.peek() {
                if ws.is_whitespace() {
                    self.i += 1;
                }
            }
            let code = u32::from_str_radix(&hex, 16).ok()?;
            char::from_u32(code).or(Some('\u{FFFD}'))
        } else {
            self.bump()
        }
    }

    fn parse_ident(&mut self) -> Option<String> {
        let mut out = String::new();
        let mut first = true;
        while let Some(ch) = self.peek() {
            if ch == '\\' {
                self.i += 1;
                out.push(self.parse_escape()?);
                first = false;
                continue;
            }
            if is_ident_char(ch, first) {
                out.push(ch);
                self.i += 1;
                first = false;
            } else {
                break;
            }
        }
        if out.is_empty() {
            None
        } else {
            Some(out)
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        let q = self.bump()?;
        if q != '"' && q != '\'' {
            return None;
        }
        let mut out = String::new();
        loop {
            let ch = self.bump()?;
            if ch == q {
                return Some(out);
            }
            if ch == '\\' {
                if let Some(next) = self.peek() {
                    if next == '\n' {
                        self.i += 1;
                        continue;
                    }
                }
                out.push(self.parse_escape()?);
            } else {
                out.push(ch);
            }
        }
    }

    fn parse_parens(&mut self) -> Option<String> {
        if self.bump() != Some('(') {
            return None;
        }
        let mut depth = 1i32;
        let mut out = String::new();
        let mut quote: Option<char> = None;
        let mut escaped = false;
        while let Some(ch) = self.bump() {
            if let Some(q) = quote {
                out.push(ch);
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                }
                continue;
            }
            match ch {
                '"' | '\'' => {
                    quote = Some(ch);
                    out.push(ch);
                }
                '(' => {
                    depth += 1;
                    out.push(ch);
                }
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(out);
                    }
                    out.push(ch);
                }
                _ => out.push(ch),
            }
        }
        None
    }

    fn parse_attr(&mut self) -> Option<AttrSelector> {
        if self.bump() != Some('[') {
            return None;
        }
        self.skip_ws();
        let name = self.parse_ident()?;
        self.skip_ws();
        if self.peek() == Some(']') {
            self.bump();
            return Some(AttrSelector {
                name: name.to_ascii_lowercase(),
                op: AttrOp::Exists,
                value: String::new(),
                case_insensitive: false,
            });
        }
        let op = match self.bump()? {
            '=' => AttrOp::Equals,
            '~' => {
                if self.bump() != Some('=') {
                    return None;
                }
                AttrOp::Includes
            }
            '|' => {
                if self.bump() != Some('=') {
                    return None;
                }
                AttrOp::DashMatch
            }
            '^' => {
                if self.bump() != Some('=') {
                    return None;
                }
                AttrOp::Prefix
            }
            '$' => {
                if self.bump() != Some('=') {
                    return None;
                }
                AttrOp::Suffix
            }
            '*' => {
                if self.bump() != Some('=') {
                    return None;
                }
                AttrOp::Substring
            }
            _ => return None,
        };
        self.skip_ws();
        let value = match self.peek()? {
            '"' | '\'' => self.parse_string()?,
            _ => {
                let mut val = String::new();
                while let Some(ch) = self.peek() {
                    if ch.is_whitespace() || ch == ']' {
                        break;
                    }
                    self.i += 1;
                    if ch == '\\' {
                        val.push(self.parse_escape()?);
                    } else {
                        val.push(ch);
                    }
                }
                if val.is_empty() {
                    return None;
                }
                val
            }
        };
        self.skip_ws();
        let mut case_insensitive = false;
        if let Some(ch) = self.peek() {
            if ch == 'i' || ch == 'I' {
                case_insensitive = true;
                self.i += 1;
                self.skip_ws();
            } else if ch == 's' || ch == 'S' {
                self.i += 1;
                self.skip_ws();
            }
        }
        if self.bump() != Some(']') {
            return None;
        }
        Some(AttrSelector {
            name: name.to_ascii_lowercase(),
            op,
            value,
            case_insensitive,
        })
    }

    fn parse_pseudo_class(&mut self) -> Option<PseudoClass> {
        if self.bump() != Some(':') {
            return None;
        }
        let name = self.parse_ident()?.to_ascii_lowercase();
        let args = if self.peek() == Some('(') {
            Some(self.parse_parens()?)
        } else {
            None
        };
        match name.as_str() {
            "root" if args.is_none() => Some(PseudoClass::Root),
            "scope" if args.is_none() => Some(PseudoClass::Root),
            "first-child" if args.is_none() => Some(PseudoClass::FirstChild),
            "last-child" if args.is_none() => Some(PseudoClass::LastChild),
            "only-child" if args.is_none() => Some(PseudoClass::OnlyChild),
            "first-of-type" if args.is_none() => Some(PseudoClass::FirstOfType),
            "last-of-type" if args.is_none() => Some(PseudoClass::LastOfType),
            "only-of-type" if args.is_none() => Some(PseudoClass::OnlyOfType),
            "empty" if args.is_none() => Some(PseudoClass::Empty),
            "link" if args.is_none() => Some(PseudoClass::Link),
            "any-link" if args.is_none() => Some(PseudoClass::AnyLink),
            "checked" if args.is_none() => Some(PseudoClass::Checked),
            "disabled" if args.is_none() => Some(PseudoClass::Disabled),
            "enabled" if args.is_none() => Some(PseudoClass::Enabled),
            "required" if args.is_none() => Some(PseudoClass::Required),
            "optional" if args.is_none() => Some(PseudoClass::Optional),
            "valid" if args.is_none() => Some(PseudoClass::Valid),
            "invalid" if args.is_none() => Some(PseudoClass::Invalid),
            "in-range" if args.is_none() => Some(PseudoClass::InRange),
            "out-of-range" if args.is_none() => Some(PseudoClass::OutOfRange),
            "hover" if args.is_none() => Some(PseudoClass::Hover),
            "focus" if args.is_none() => Some(PseudoClass::Focus),
            "focus-within" if args.is_none() => Some(PseudoClass::FocusWithin),
            "focus-visible" if args.is_none() => Some(PseudoClass::FocusVisible),
            "active" if args.is_none() => Some(PseudoClass::Active),
            "target" if args.is_none() => Some(PseudoClass::Target),
            "open" if args.is_none() => Some(PseudoClass::Open),
            "nth-child" => {
                let (a, b, of) = parse_nth_with_of(&args?, self.depth)?;
                Some(match of {
                    Some(list) => PseudoClass::NthChildOf(a, b, list),
                    None => PseudoClass::NthChild(a, b),
                })
            }
            "nth-last-child" => {
                let (a, b, of) = parse_nth_with_of(&args?, self.depth)?;
                Some(match of {
                    Some(list) => PseudoClass::NthLastChildOf(a, b, list),
                    None => PseudoClass::NthLastChild(a, b),
                })
            }
            "nth-of-type" => {
                let (a, b) = parse_nth(&args?)?;
                Some(PseudoClass::NthOfType(a, b))
            }
            "nth-last-of-type" => {
                let (a, b) = parse_nth(&args?)?;
                Some(PseudoClass::NthLastOfType(a, b))
            }
            "not" => {
                let list = parse_pseudo_selector_list(&args?, false, self.depth + 1)?;
                if list.is_empty() {
                    None
                } else {
                    Some(PseudoClass::Not(list))
                }
            }
            "is" => {
                let list =
                    parse_pseudo_selector_list(&args?, true, self.depth + 1).unwrap_or_default();
                Some(PseudoClass::Is(list))
            }
            "where" => {
                let list =
                    parse_pseudo_selector_list(&args?, true, self.depth + 1).unwrap_or_default();
                Some(PseudoClass::Where(list))
            }
            "has" => {
                let raw = args?;
                let list = parse_relative_selector_list(&raw, true, self.depth + 1)?;
                Some(PseudoClass::Has(list))
            }
            "lang" => {
                let ranges = parse_lang_ranges(&args?)?;
                Some(PseudoClass::Lang(ranges))
            }
            "dir" => {
                let raw = args?;
                let d = raw.trim().to_ascii_lowercase();
                match d.as_str() {
                    "ltr" => Some(PseudoClass::Dir(true)),
                    "rtl" => Some(PseudoClass::Dir(false)),
                    _ => Some(PseudoClass::Never),
                }
            }
            "read-only" if args.is_none() => Some(PseudoClass::ReadOnly),
            "read-write" if args.is_none() => Some(PseudoClass::ReadWrite),
            "placeholder-shown" if args.is_none() => Some(PseudoClass::PlaceholderShown),
            "indeterminate" if args.is_none() => Some(PseudoClass::Indeterminate),
            // Known-but-unsupported/dynamic pseudo-classes never match, and
            // unknown pseudo-classes likewise don't invalidate the selector.
            _ => {
                let _ = args;
                Some(PseudoClass::Never)
            }
        }
    }

    fn starts_pseudo_element(&self) -> bool {
        if self.peek() != Some(':') {
            return false;
        }
        if self.peek_at(1) == Some(':') {
            return true;
        }
        let mut probe = self.clone();
        probe.bump();
        match probe.parse_ident() {
            Some(name) => pseudo_element_legacy_name(&name.to_ascii_lowercase()),
            None => false,
        }
    }

    fn parse_pseudo_element(&mut self) -> Option<Pseudo> {
        if self.bump() != Some(':') {
            return None;
        }
        if self.peek() == Some(':') {
            self.bump();
        }
        let name = self.parse_ident()?.to_ascii_lowercase();
        match name.as_str() {
            "before" => Some(Pseudo::Before),
            "after" => Some(Pseudo::After),
            _ => None,
        }
    }

    fn parse_compound(&mut self) -> Option<Compound> {
        let mut compound = Compound::empty();
        let mut any = false;
        if self.peek() == Some('*') {
            self.bump();
            any = true;
        } else if self.starts_ident() {
            let tag = self.parse_ident()?;
            compound.tag = Some(tag.to_ascii_lowercase());
            any = true;
        }
        loop {
            match self.peek() {
                Some('#') => {
                    self.bump();
                    let id = self.parse_ident()?;
                    if compound.id.is_none() {
                        compound.id = Some(id.clone());
                    }
                    compound.ids.push(id);
                    any = true;
                }
                Some('.') => {
                    self.bump();
                    let class = self.parse_ident()?;
                    compound.classes.push(class);
                    any = true;
                }
                Some('[') => {
                    let attr = self.parse_attr()?;
                    compound.attrs.push(attr);
                    any = true;
                }
                Some(':') => {
                    if self.peek_at(1) == Some(':') {
                        break;
                    }
                    let mut probe = self.clone();
                    probe.bump();
                    if let Some(name) = probe.parse_ident() {
                        if pseudo_element_legacy_name(&name.to_ascii_lowercase()) {
                            break;
                        }
                    }
                    let pseudo = self.parse_pseudo_class()?;
                    compound.pseudos.push(pseudo);
                    any = true;
                }
                _ => break,
            }
        }
        if any {
            Some(compound)
        } else {
            None
        }
    }
}

fn is_ident_char(ch: char, first: bool) -> bool {
    if ch.is_ascii_alphabetic() || ch == '_' || ch == '-' || (ch as u32) >= 0x80 {
        true
    } else if !first && ch.is_ascii_digit() {
        true
    } else {
        false
    }
}

/// Split a comma-separated list at the top level, respecting quotes, escapes,
/// parentheses and brackets.
fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (i, ch) in s.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' | '\'' => quote = Some(ch),
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            ',' if paren == 0 && bracket == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

fn parse_pseudo_selector_list(
    text: &str,
    forgiving: bool,
    depth: usize,
) -> Option<Vec<Selector>> {
    let mut list = Vec::new();
    for part in split_top_level_commas(text) {
        let part = part.trim();
        if part.is_empty() {
            if forgiving {
                continue;
            }
            return None;
        }
        match parse_selector_text(part, depth) {
            Some(sel) if sel.pseudo == Pseudo::None => list.push(sel),
            Some(_) => {
                if !forgiving {
                    return None;
                }
            }
            None => {
                if !forgiving {
                    return None;
                }
            }
        }
    }
    Some(list)
}

fn parse_selector_text(text: &str, depth: usize) -> Option<Selector> {
    if depth > MAX_SELECTOR_NESTING {
        return None;
    }
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let chars: Vec<char> = trimmed.chars().collect();
    let mut p = SP {
        c: &chars,
        i: 0,
        depth,
    };
    let first = p.parse_compound()?;
    let mut parts = vec![first];
    let mut combinators: Vec<Combinator> = Vec::new();
    let mut pseudo = Pseudo::None;
    loop {
        let had_ws = p.skip_ws();
        if p.eof() {
            break;
        }
        if p.starts_pseudo_element() {
            let pe = p.parse_pseudo_element()?;
            pseudo = pe;
            p.skip_ws();
            if !p.eof() {
                return None;
            }
            break;
        }
        let explicit = match p.peek() {
            Some('>') => Some(Combinator::Child),
            Some('+') => Some(Combinator::AdjacentSibling),
            Some('~') => Some(Combinator::GeneralSibling),
            _ => None,
        };
        if let Some(comb) = explicit {
            p.bump();
            p.skip_ws();
            combinators.push(comb);
        } else if had_ws {
            combinators.push(Combinator::Descendant);
        } else {
            return None;
        }
        let next = p.parse_compound()?;
        if parts.len() >= MAX_SELECTOR_PARTS {
            return None;
        }
        parts.push(next);
    }
    if parts.is_empty() {
        return None;
    }
    Some(Selector {
        parts,
        pseudo,
        combinators,
    })
}

#[derive(Default)]
struct InteractionRules {
    hover: bool,
    active: bool,
    focus: bool,
    focus_visible: bool,
    target: bool,
}

impl Selector {
    fn interaction_rules(&self, rules: &mut InteractionRules) {
        for pseudo in self.parts.iter().flat_map(|part| &part.pseudos) {
            match pseudo {
                PseudoClass::Hover => rules.hover = true,
                PseudoClass::Active => rules.active = true,
                PseudoClass::Focus | PseudoClass::FocusWithin => rules.focus = true,
                PseudoClass::FocusVisible => rules.focus_visible = true,
                PseudoClass::Target => rules.target = true,
                PseudoClass::Not(list)
                | PseudoClass::Is(list)
                | PseudoClass::Where(list)
                | PseudoClass::NthChildOf(_, _, list)
                | PseudoClass::NthLastChildOf(_, _, list) => {
                    for selector in list {
                        selector.interaction_rules(rules);
                    }
                }
                PseudoClass::Has(list) => {
                    for relative in list {
                        relative.selector.interaction_rules(rules);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn parse(text: &str) -> Option<Selector> {
        parse_selector_text(text, 0)
    }

    /// Match a normal element. `ancestors` runs from the root to `el`'s parent
    /// (a trailing `el` entry is ignored, so callers passing a path including
    /// `el` also work). Sibling/nth selectors use the parent's children, so
    /// passing the parent as the last ancestor is required for those.
    pub fn matches(&self, el: &Element, ancestors: &[&Element]) -> bool {
        self.pseudo == Pseudo::None && self.matches_internal(el, ancestors)
    }

    /// Match a generated pseudo-element (`::before` / `::after`) of `el`.
    pub fn matches_pseudo(&self, el: &Element, ancestors: &[&Element], want: Pseudo) -> bool {
        self.pseudo == want && self.matches_internal(el, ancestors)
    }

    fn matches_internal(&self, el: &Element, ancestors: &[&Element]) -> bool {
        let anc = strip_self(el, ancestors);
        let Some(last) = self.parts.len().checked_sub(1) else {
            return false;
        };
        self.match_at(el, anc, last)
    }

    fn match_at(&self, el: &Element, ancestors: &[&Element], idx: usize) -> bool {
        if !self.parts[idx].matches_element(el, ancestors) {
            return false;
        }
        if idx == 0 {
            return true;
        }
        let comb = self
            .combinators
            .get(idx - 1)
            .copied()
            .unwrap_or(Combinator::Descendant);
        match comb {
            Combinator::Descendant => {
                for k in (0..ancestors.len()).rev() {
                    if self.match_at(ancestors[k], &ancestors[..k], idx - 1) {
                        return true;
                    }
                }
                false
            }
            Combinator::Child => {
                if let Some(parent) = ancestors.last() {
                    self.match_at(parent, &ancestors[..ancestors.len() - 1], idx - 1)
                } else {
                    false
                }
            }
            Combinator::AdjacentSibling => {
                let Some(prev) = previous_element_sibling(el, ancestors) else {
                    return false;
                };
                self.match_at(prev, ancestors, idx - 1)
            }
            Combinator::GeneralSibling => {
                if !element_is_in_parent(el, ancestors) {
                    return false;
                }
                let Some(parent) = ancestors.last() else {
                    return false;
                };
                for node in &parent.children {
                    if let Node::Element(sib) = node {
                        if std::ptr::eq(sib, el) {
                            break;
                        }
                        if self.match_at(sib, ancestors, idx - 1) {
                            return true;
                        }
                    }
                }
                false
            }
        }
    }

    pub fn specificity(&self) -> Specificity {
        let mut score = Specificity::default();
        for part in &self.parts {
            score = score.add(part.specificity());
        }
        if self.pseudo != Pseudo::None {
            score.tags += 1;
        }
        score
    }

    fn relative_relation(
        &self,
        anchor: &Element,
        el: &Element,
        ancestors: &[&Element],
        leading: Combinator,
    ) -> bool {
        match leading {
            Combinator::Descendant => ancestors.iter().any(|a| std::ptr::eq(*a, anchor)),
            Combinator::Child => ancestors
                .last()
                .map_or(false, |p| std::ptr::eq(*p, anchor)),
            Combinator::AdjacentSibling => {
                previous_element_sibling(el, ancestors).map_or(false, |p| std::ptr::eq(p, anchor))
            }
            Combinator::GeneralSibling => {
                if !element_is_in_parent(el, ancestors) {
                    return false;
                }
                let Some(parent) = ancestors.last() else {
                    return false;
                };
                for node in &parent.children {
                    if let Node::Element(sib) = node {
                        if std::ptr::eq(sib, el) {
                            return false;
                        }
                        if std::ptr::eq(sib, anchor) {
                            return true;
                        }
                    }
                }
                false
            }
        }
    }

    fn match_relative_at(
        &self,
        el: &Element,
        ancestors: &[&Element],
        idx: usize,
        anchor: &Element,
        leading: Combinator,
    ) -> bool {
        if !self.parts[idx].matches_element(el, ancestors) {
            return false;
        }
        if idx == 0 {
            return self.relative_relation(anchor, el, ancestors, leading);
        }
        let comb = self
            .combinators
            .get(idx - 1)
            .copied()
            .unwrap_or(Combinator::Descendant);
        match comb {
            Combinator::Descendant => {
                for k in (0..ancestors.len()).rev() {
                    if self.match_relative_at(
                        ancestors[k],
                        &ancestors[..k],
                        idx - 1,
                        anchor,
                        leading,
                    ) {
                        return true;
                    }
                }
                false
            }
            Combinator::Child => {
                if let Some(parent) = ancestors.last() {
                    self.match_relative_at(
                        parent,
                        &ancestors[..ancestors.len() - 1],
                        idx - 1,
                        anchor,
                        leading,
                    )
                } else {
                    false
                }
            }
            Combinator::AdjacentSibling => {
                let Some(prev) = previous_element_sibling(el, ancestors) else {
                    return false;
                };
                self.match_relative_at(prev, ancestors, idx - 1, anchor, leading)
            }
            Combinator::GeneralSibling => {
                if !element_is_in_parent(el, ancestors) {
                    return false;
                }
                let Some(parent) = ancestors.last() else {
                    return false;
                };
                for node in &parent.children {
                    if let Node::Element(sib) = node {
                        if std::ptr::eq(sib, el) {
                            break;
                        }
                        if self.match_relative_at(sib, ancestors, idx - 1, anchor, leading) {
                            return true;
                        }
                    }
                }
                false
            }
        }
    }
}

fn search_descendant_relative<'a, F>(
    node: &'a Element,
    path: &mut Vec<&'a Element>,
    pred: &F,
) -> bool
where
    F: Fn(&'a Element, &[&'a Element]) -> bool,
{
    let initial_len = path.len();
    let mut stack: Vec<(&'a Element, usize, usize)> = vec![(node, 0, 0)];
    while let Some(frame_idx) = stack.len().checked_sub(1) {
        let (current, idx, depth) = stack[frame_idx];
        if depth >= MAX_HAS_MATCH_DEPTH {
            stack.pop();
            path.truncate(initial_len + stack.len().saturating_sub(1));
            continue;
        }
        let mut next_idx = idx;
        let mut found: Option<&'a Element> = None;
        while next_idx < current.children.len() {
            let child = &current.children[next_idx];
            next_idx += 1;
            if let Node::Element(child_el) = child {
                found = Some(child_el);
                break;
            }
        }
        stack[frame_idx].1 = next_idx;
        let Some(child) = found else {
            stack.pop();
            path.truncate(initial_len + stack.len().saturating_sub(1));
            continue;
        };
        if pred(child, path) {
            path.truncate(initial_len);
            return true;
        }
        path.push(child);
        stack.push((child, 0, depth + 1));
    }
    path.truncate(initial_len);
    false
}

impl RelativeSelector {
    fn matches_anchor<'a>(&self, anchor: &'a Element, ancestors: &'a [&'a Element]) -> bool {
        let last = match self.selector.parts.len().checked_sub(1) {
            Some(i) => i,
            None => return false,
        };
        let pred = |cand: &'a Element, path: &[&'a Element]| {
            self.selector
                .match_relative_at(cand, path, last, anchor, self.leading)
        };
        match self.leading {
            Combinator::Descendant | Combinator::Child => {
                let mut path: Vec<&'a Element> = ancestors.iter().copied().collect();
                path.push(anchor);
                search_descendant_relative(anchor, &mut path, &pred)
            }
            Combinator::AdjacentSibling | Combinator::GeneralSibling => {
                let Some(parent) = ancestors.last().copied() else {
                    return false;
                };
                let mut after_anchor = false;
                for node in &parent.children {
                    if let Node::Element(sib) = node {
                        if std::ptr::eq(sib, anchor) {
                            after_anchor = true;
                            continue;
                        }
                        if !after_anchor {
                            continue;
                        }
                        let mut path: Vec<&'a Element> = ancestors.to_vec();
                        if pred(sib, &path) {
                            return true;
                        }
                        path.push(sib);
                        if search_descendant_relative(sib, &mut path, &pred) {
                            return true;
                        }
                        if self.leading == Combinator::AdjacentSibling {
                            break;
                        }
                    }
                }
                false
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFace {
    pub family: String,
    pub weight: u32,
    pub italic: bool,
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct Rule {
    pub selector: Selector,
    pub specificity: Specificity,
    pub order: usize,
    pub declarations: Vec<(String, String, bool)>,
    /// Index into `StyleSheet::layers` for rules inside an `@layer` block
    /// (`None` = unlayered).
    pub layer: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct StyleSheet {
    pub rules: Vec<Rule>,
    pub font_faces: Vec<FontFace>,
    pub keyframes: Vec<KeyframesRule>,
    /// Cascade layer names in first-declaration order (including implicit
    /// parent prefixes for nested layers and generated anonymous names).
    pub layers: Vec<String>,
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut chars = css.chars().peekable();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            out.push(ch);
            continue;
        }
        if ch == '/' && chars.peek() == Some(&'*') {
            chars.next();
            let mut prev_star = false;
            for c in chars.by_ref() {
                if prev_star && c == '/' {
                    break;
                }
                prev_star = c == '*';
            }
            continue;
        }
        out.push(ch);
    }
    out
}

fn split_declaration_parts(block: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in block.chars() {
        if let Some(q) = quote {
            current.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if escaped {
            escaped = false;
            current.push(ch);
            continue;
        }
        match ch {
            '\\' => {
                escaped = true;
                current.push(ch);
            }
            '"' | '\'' => {
                quote = Some(ch);
                current.push(ch);
            }
            '(' => {
                paren += 1;
                current.push(ch);
            }
            ')' => {
                paren = (paren - 1).max(0);
                current.push(ch);
            }
            '[' => {
                bracket += 1;
                current.push(ch);
            }
            ']' => {
                bracket = (bracket - 1).max(0);
                current.push(ch);
            }
            ';' if paren == 0 && bracket == 0 => {
                out.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    out
}

fn find_top_level_colon(part: &str) -> Option<usize> {
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (i, ch) in part.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' | '\'' => quote = Some(ch),
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            ':' if paren == 0 && bracket == 0 => return Some(i),
            _ => {}
        }
    }
    None
}

/// Split a trailing `!important` (case-insensitive, arbitrary whitespace)
/// from a declaration value.
fn split_important(raw: &str) -> (&str, bool) {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut last_bang: Option<usize> = None;
    for (i, ch) in raw.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' | '\'' => quote = Some(ch),
            '!' => last_bang = Some(i),
            _ => {}
        }
    }
    if let Some(bang) = last_bang {
        if raw[bang + 1..].trim().eq_ignore_ascii_case("important") {
            return (raw[..bang].trim(), true);
        }
    }
    (raw.trim(), false)
}

fn valid_property_name(prop: &str) -> bool {
    if let Some(rest) = prop.strip_prefix("--") {
        return !rest.is_empty()
            && !rest
                .chars()
                .any(|c| c.is_whitespace() || matches!(c, ':' | ';' | '{' | '}'));
    }
    if prop.is_empty() {
        return false;
    }
    let mut chars = prop.chars();
    let first = chars.next().unwrap();
    if !(first.is_ascii_alphabetic() || first == '_' || first == '-') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn parse_declarations(block: &str) -> Vec<(String, String, bool)> {
    let cleaned = strip_comments(block);
    let mut out = Vec::new();
    for part in split_declaration_parts(&cleaned) {
        let Some(colon) = find_top_level_colon(&part) else {
            continue;
        };
        let raw_prop = part[..colon].trim();
        if raw_prop.is_empty() {
            continue;
        }
        let prop = if raw_prop.starts_with("--") {
            raw_prop.to_string()
        } else {
            raw_prop.to_ascii_lowercase()
        };
        if !valid_property_name(&prop) {
            continue;
        }
        let raw_value = part[colon + 1..].trim();
        if raw_value.is_empty() {
            continue;
        }
        let (value_text, important) = split_important(raw_value);
        let value = value_text.trim().to_string();
        if !value.is_empty() {
            out.push((prop, value, important));
        }
    }
    out
}

pub fn parse_stylesheet(css: &str) -> StyleSheet {
    parse_stylesheet_with_viewport(
        css,
        Viewport {
            width: 1280.0,
            height: 800.0,
        },
    )
}

pub fn parse_stylesheet_with_viewport(css: &str, vp: Viewport) -> StyleSheet {
    let css = strip_comments(css);
    let mut sheet = StyleSheet::default();
    let mut order = 0usize;
    parse_css_block(&css, &mut sheet, &mut order, vp, 0, None, "");
    sheet
}

fn find_matching_brace(css: &str, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut paren = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut chars = css[open..].char_indices();
    while let Some((rel, ch)) = chars.next() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' | '\'' => quote = Some(ch),
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '{' if paren == 0 => depth += 1,
            '}' if paren == 0 => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + rel);
                }
            }
            _ => {}
        }
    }
    None
}

fn parse_font_face_block(inner: &str, sheet: &mut StyleSheet) {
    let decls = parse_declarations(inner);
    let mut family: Option<String> = None;
    let mut weight = 400u32;
    let mut italic = false;
    let mut src: Option<String> = None;
    for (prop, value, _) in &decls {
        match prop.as_str() {
            "font-family" => {
                let fam = value
                    .trim()
                    .trim_matches(|c| c == '"' || c == '\'')
                    .to_string();
                if !fam.is_empty() {
                    family = Some(fam);
                }
            }
            "font-weight" => {
                let v = value.trim().to_ascii_lowercase();
                weight = match v.as_str() {
                    "bold" | "bolder" => 700,
                    "normal" | "lighter" => 400,
                    other => other.parse().unwrap_or(400),
                };
            }
            "font-style" => {
                italic = matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "italic" | "oblique"
                );
            }
            "src" => {
                // The backend currently accepts TTF/OTF, so keep looking past
                // WOFF candidates even when they have a cache-busting query.
                if let Some((_, url)) = css_urls(&value).find(|(_, url)| {
                    let path = url.split(['?', '#']).next().unwrap_or_default().to_ascii_lowercase();
                    !path.ends_with(".woff2") && !path.ends_with(".woff")
                }) {
                    src = Some(unescape_css_string(url));
                }
            }
            _ => {}
        }
    }
    if let (Some(family), Some(url)) = (family, src) {
        sheet.font_faces.push(FontFace {
            family,
            weight,
            italic,
            url,
        });
    }
}

fn valid_custom_ident(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let second = name.chars().nth(1);
    let ok_first = first.is_alphabetic()
        || first == '_'
        || (first == '-'
            && second.is_some_and(|c| c.is_alphabetic() || c == '_' || c == '-'));
    if !ok_first {
        return false;
    }
    name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

fn parse_keyframes_name(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    let unquoted = if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"'))
            || (t.starts_with('\'') && t.ends_with('\'')))
    {
        t[1..t.len() - 1].trim()
    } else {
        t
    };
    if unquoted.is_empty() || unquoted.eq_ignore_ascii_case("none") {
        return None;
    }
    if !valid_custom_ident(unquoted) {
        return None;
    }
    Some(unquoted.to_string())
}

fn parse_keyframe_selectors(text: &str) -> Vec<f32> {
    let mut out = Vec::new();
    for part in split_top_level_commas(text) {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        let lower = p.to_ascii_lowercase();
        if lower == "from" {
            out.push(0.0);
            continue;
        }
        if lower == "to" {
            out.push(1.0);
            continue;
        }
        if let Some(pct) = lower.strip_suffix('%') {
            if let Some(v) = parse_number(pct) {
                if v.is_finite() {
                    out.push((v / 100.0).clamp(0.0, 1.0));
                }
            }
        }
    }
    out
}

fn parse_keyframe_bg_position_token(token: &str) -> Option<f32> {
    let t = token.trim().to_ascii_lowercase();
    match t.as_str() {
        "left" | "top" => Some(0.0),
        "center" => Some(50.0),
        "right" | "bottom" => Some(100.0),
        _ => {
            let num = t.strip_suffix('%')?;
            let v = parse_number(num)?;
            if v.is_finite() {
                Some(v)
            } else {
                None
            }
        }
    }
}

/// Parse a keyframe `background-position` value into `(x_pct, y_pct)`.
///
/// Only keywords and percentages are supported in keyframes (px lengths are
/// ignored). A single value sets the other axis to center (50%).
fn parse_keyframe_bg_position_value(value: &str) -> Option<(f32, f32)> {
    let tokens: Vec<&str> = split_value_tokens(value)
        .into_iter()
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.is_empty() || tokens.len() > 2 {
        return None;
    }
    if tokens.len() == 1 {
        let lower = tokens[0].to_ascii_lowercase();
        if matches!(lower.as_str(), "top" | "bottom") {
            let y = parse_keyframe_bg_position_token(&lower)?;
            return Some((50.0, y));
        }
        let x = parse_keyframe_bg_position_token(&lower)?;
        return Some((x, 50.0));
    }
    let first_lower = tokens[0].to_ascii_lowercase();
    let second_lower = tokens[1].to_ascii_lowercase();
    if matches!(first_lower.as_str(), "top" | "bottom") {
        let y = parse_keyframe_bg_position_token(&first_lower)?;
        let x = parse_keyframe_bg_position_token(&second_lower)?;
        return Some((x, y));
    }
    let x = parse_keyframe_bg_position_token(&first_lower)?;
    let y = parse_keyframe_bg_position_token(&second_lower)?;
    if first_lower == "center" && matches!(second_lower.as_str(), "left" | "right") {
        return Some((y, x));
    }
    Some((x, y))
}

fn parse_keyframes_block(inner: &str, name: &str, sheet: &mut StyleSheet) {
    let mut frames: Vec<Keyframe> = Vec::new();
    let mut pos = 0usize;
    while pos < inner.len() {
        while let Some(ch) = inner[pos..].chars().next() {
            if ch.is_whitespace() {
                pos += ch.len_utf8();
            } else {
                break;
            }
        }
        if pos >= inner.len() {
            break;
        }
        let start = pos;
        let mut quote: Option<char> = None;
        let mut escaped = false;
        let mut paren = 0i32;
        let mut bracket = 0i32;
        let mut open: Option<usize> = None;
        let mut skip_to: Option<usize> = None;
        for (rel, ch) in inner[pos..].char_indices() {
            let abs = pos + rel;
            if let Some(q) = quote {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                }
                continue;
            }
            if escaped {
                escaped = false;
                continue;
            }
            match ch {
                '\\' => escaped = true,
                '"' | '\'' => quote = Some(ch),
                '(' => paren += 1,
                ')' => paren = (paren - 1).max(0),
                '[' => bracket += 1,
                ']' => bracket = (bracket - 1).max(0),
                '{' if paren == 0 && bracket == 0 => {
                    open = Some(abs);
                    break;
                }
                ';' | '}' if paren == 0 && bracket == 0 => {
                    skip_to = Some(abs);
                    break;
                }
                _ => {}
            }
        }
        let Some(open_pos) = open else {
            if let Some(s) = skip_to {
                pos = s + 1;
                continue;
            }
            break;
        };
        let selector_text = inner[start..open_pos].trim();
        let Some(close) = find_matching_brace(inner, open_pos) else {
            break;
        };
        let decl_text = &inner[open_pos + 1..close];
        pos = close + 1;
        if selector_text.is_empty() {
            continue;
        }
        let offsets = parse_keyframe_selectors(selector_text);
        if offsets.is_empty() {
            continue;
        }
        let mut props = KeyframeProps::default();
        for (prop, value, _) in parse_declarations(decl_text) {
            match prop.as_str() {
                "opacity" => {
                    if let Some(v) = parse_opacity_value(&value) {
                        props.opacity = Some(v);
                    }
                }
                "transform" => {
                    if let Some(t) = parse_transform_value(&value) {
                        props.transform = Some(t);
                    }
                }
                "stroke-dashoffset" => {
                    if let Some(v) = svg_length_syntax_px(&value, true) {
                        props.stroke_dashoffset = Some(v);
                    }
                }
                "r" => {
                    if let Some(v) = svg_length_syntax_px(&value, false) {
                        props.r = Some(v);
                    }
                }
                "background-position" => {
                    if let Some((x, y)) = parse_keyframe_bg_position_value(&value) {
                        props.background_pos_x_pct = Some(x);
                        props.background_pos_y_pct = Some(y);
                    }
                }
                _ => {}
            }
        }
        for offset in offsets {
            frames.push(Keyframe {
                offset,
                props: props.clone(),
            });
        }
    }
    if !frames.is_empty() {
        sheet.keyframes.push(KeyframesRule {
            name: name.to_string(),
            frames,
        });
    }
}

fn strip_outer_parens(s: &str) -> Option<&str> {
    let s = s.trim();
    if !s.starts_with('(') {
        return None;
    }
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (i, ch) in s.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' | '\'' => quote = Some(ch),
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    if i == s.len() - 1 {
                        return Some(&s[1..i]);
                    }
                    return None;
                }
            }
            _ => {}
        }
    }
    None
}

fn split_top_level_keyword<'a>(s: &'a str, kw: &str) -> Option<Vec<&'a str>> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < s.len() {
        let ch = s[i..].chars().next()?;
        let len = ch.len_utf8();
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            i += len;
            continue;
        }
        if escaped {
            escaped = false;
            i += len;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' | '\'' => quote = Some(ch),
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            _ => {}
        }
        if paren == 0 && bracket == 0 && quote.is_none() {
            let end = i + kw.len();
            if end <= s.len()
                && s[i..end].eq_ignore_ascii_case(kw)
                && (i == 0 || bytes[i - 1].is_ascii_whitespace())
                && (end == s.len() || bytes[end].is_ascii_whitespace())
            {
                parts.push(s[start..i].trim());
                start = end;
                i = end;
                continue;
            }
        }
        i += len;
    }
    if parts.is_empty() {
        None
    } else {
        parts.push(s[start..].trim());
        Some(parts)
    }
}

fn supported_property_name(prop: &str) -> bool {
    let p = prop.trim().to_ascii_lowercase();
    if p.starts_with("--") {
        return true;
    }
    matches!(
        p.as_str(),
        "display"
            | "position"
            | "color"
            | "stroke"
            | "fill"
            | "stroke-width"
            | "stroke-dasharray"
            | "stroke-dashoffset"
            | "r"
            | "box-shadow"
            | "text-shadow"
            | "filter"
            | "-webkit-filter"
            | "drop-shadow"
            | "background"
            | "background-color"
            | "background-image"
            | "background-size"
            | "background-repeat"
            | "background-position"
            | "background-clip"
            | "-webkit-background-clip"
            | "margin"
            | "margin-top"
            | "margin-right"
            | "margin-bottom"
            | "margin-left"
            | "padding"
            | "padding-top"
            | "padding-right"
            | "padding-bottom"
            | "padding-left"
            | "outline"
            | "outline-color"
            | "outline-style"
            | "outline-width"
            | "outline-offset"
            | "border"
            | "border-color"
            | "border-style"
            | "border-width"
            | "border-top"
            | "border-right"
            | "border-bottom"
            | "border-left"
            | "border-top-width"
            | "border-right-width"
            | "border-bottom-width"
            | "border-left-width"
            | "border-top-color"
            | "border-right-color"
            | "border-bottom-color"
            | "border-left-color"
            | "border-top-style"
            | "border-right-style"
            | "border-bottom-style"
            | "border-left-style"
            | "border-radius"
            | "border-collapse"
            | "border-spacing"
            | "width"
            | "height"
            | "min-width"
            | "max-width"
            | "min-height"
            | "max-height"
            | "box-sizing"
            | "flex"
            | "flex-direction"
            | "flex-wrap"
            | "flex-flow"
            | "flex-grow"
            | "flex-shrink"
            | "flex-basis"
            | "justify-content"
            | "align-items"
            | "align-self"
            | "gap"
            | "row-gap"
            | "column-gap"
            | "grid-template-columns"
            | "grid-template-rows"
            | "grid-template-areas"
            | "grid-column-start"
            | "grid-column-end"
            | "grid-row-start"
            | "grid-row-end"
            | "grid-column"
            | "grid-row"
            | "grid-area"
            | "float"
            | "clear"
            | "top"
            | "right"
            | "bottom"
            | "left"
            | "vertical-align"
            | "text-align"
            | "text-transform"
            | "text-decoration"
            | "text-decoration-line"
            | "white-space"
            | "word-break"
            | "overflow"
            | "overflow-x"
            | "overflow-y"
            | "overflow-wrap"
            | "word-wrap"
            | "line-height"
            | "font"
            | "font-family"
            | "font-size"
            | "letter-spacing"
            | "font-weight"
            | "font-style"
            | "visibility"
            | "pointer-events"
            | "clip"
            | "list-style"
            | "list-style-type"
            | "list-style-image"
            | "aspect-ratio"
            | "content"
            | "cursor"
            | "opacity"
            | "transform"
            | "animation"
            | "animation-name"
            | "animation-duration"
            | "animation-delay"
            | "animation-iteration-count"
            | "animation-direction"
            | "animation-fill-mode"
            | "animation-timing-function"
            | "margin-inline-start"
            | "margin-inline-end"
            | "margin-block-start"
            | "margin-block-end"
            | "margin-inline"
            | "margin-block"
            | "padding-inline-start"
            | "padding-inline-end"
            | "padding-block-start"
            | "padding-block-end"
            | "padding-inline"
            | "padding-block"
            | "inset"
            | "inset-inline"
            | "inset-block"
            | "inset-inline-start"
            | "inset-inline-end"
            | "inset-block-start"
            | "inset-block-end"
            | "border-block"
            | "border-block-start"
            | "border-block-end"
            | "border-inline"
            | "border-inline-start"
            | "border-inline-end"
            | "border-block-start-width"
            | "border-block-end-width"
            | "border-inline-start-width"
            | "border-inline-end-width"
            | "border-block-start-style"
            | "border-block-end-style"
            | "border-inline-start-style"
            | "border-inline-end-style"
            | "border-block-start-color"
            | "border-block-end-color"
            | "border-inline-start-color"
            | "border-inline-end-color"
            | "align-content"
            | "justify-items"
            | "justify-self"
            | "place-items"
            | "place-content"
            | "place-self"
            | "object-fit"
            | "object-position"
            | "transform-origin"
            | "transition"
            | "transition-property"
            | "transition-duration"
            | "transition-delay"
            | "transition-timing-function"
            | "text-overflow"
            | "user-select"
            | "-webkit-user-select"
            | "-moz-user-select"
            | "-ms-user-select"
            | "appearance"
            | "-webkit-appearance"
            | "-moz-appearance"
            | "touch-action"
            | "will-change"
            | "text-wrap"
            | "font-variant"
            | "font-variant-caps"
            | "counter-reset"
            | "counter-increment"
            | "counter-set"
            | "text-size-adjust"
            | "-webkit-text-size-adjust"
            | "line-clamp"
            | "-webkit-line-clamp"
            | "-webkit-text-fill-color"
            | "-webkit-transform"
            | "-webkit-transition"
            | "-webkit-transition-property"
            | "-webkit-transition-duration"
            | "-webkit-transition-delay"
            | "-webkit-transition-timing-function"
            | "all"
    )
}

fn supports_decl_matches(decl: &str) -> bool {
    let Some((prop, val)) = decl.split_once(':') else {
        return false;
    };
    if !supported_property_name(prop) {
        return false;
    }
    let p = prop.trim().to_ascii_lowercase();
    let v = val.trim().to_ascii_lowercase();
    if v.is_empty() {
        return false;
    }
    if !p.starts_with("--")
        && matches!(
            v.as_str(),
            "inherit" | "initial" | "unset" | "revert" | "revert-layer"
        )
    {
        return true;
    }
    if p == "border-color" {
        if v.contains("var(") {
            return true;
        }
        let tokens = split_value_tokens(&v);
        return (1..=4).contains(&tokens.len())
            && tokens.iter().all(|t| {
                let t = t.trim();
                t == "currentcolor" || t == "transparent" || parse_color(t).is_some()
            });
    }
    if p == "display" {
        return matches!(
            v.as_str(),
            "none"
                | "block"
                | "inline"
                | "inline-block"
                | "flex"
                | "inline-flex"
                | "grid"
                | "inline-grid"
                | "table"
                | "inline-table"
                | "table-row"
                | "table-cell"
                | "table-row-group"
                | "table-header-group"
                | "table-footer-group"
                | "table-caption"
                | "list-item"
                | "flow-root"
                | "table-column"
                | "table-column-group"
                | "inline-list-item"
                | "-webkit-box"
                | "-webkit-inline-box"
                | "-webkit-flex"
                | "-ms-flexbox"
                | "-ms-inline-flexbox"
        );
    }
    if p == "position" {
        return matches!(v.as_str(), "static" | "relative" | "absolute" | "fixed");
    }
    if matches!(p.as_str(), "stroke" | "fill") {
        return matches!(v.as_str(), "none" | "transparent" | "currentcolor")
            || parse_color(&v).is_some()
            || v.contains("var(");
    }
    if p == "stroke-width" {
        return matches!(v.as_str(), "thin" | "medium" | "thick")
            || stroke_width_syntax_valid(&v)
            || v.contains("var(");
    }
    if p == "stroke-dasharray" {
        return v == "none" || stroke_dasharray_syntax_valid(&v) || v.contains("var(");
    }
    if p == "stroke-dashoffset" {
        return svg_length_syntax_px(&v, true).is_some() || v.contains("var(");
    }
    if p == "r" {
        return svg_length_syntax_px(&v, false).is_some() || v.contains("var(");
    }
    if p == "box-shadow" {
        return v == "none" || box_shadow_syntax_valid(&v) || v.contains("var(");
    }
    if p == "text-shadow" {
        return v == "none" || text_shadow_syntax_valid(&v) || v.contains("var(");
    }
    if matches!(p.as_str(), "filter" | "-webkit-filter") {
        return v == "none" || filter_syntax_valid(&v) || v.contains("var(");
    }
    if p == "drop-shadow" {
        return drop_shadow_syntax_valid(&v) || v.contains("var(");
    }
    if p == "box-sizing" {
        return matches!(v.as_str(), "content-box" | "border-box");
    }
    if p == "flex-direction" {
        return parse_flex_direction_value(&v).is_some();
    }
    if p == "flex-wrap" {
        return parse_flex_wrap_value(&v).is_some();
    }
    if p == "flex-flow" {
        return parse_flex_flow(&v).is_some();
    }
    if matches!(p.as_str(), "grid-template-columns" | "grid-template-rows") {
        return grid_template_value_is_valid(&v);
    }
    if p == "grid-template-areas" {
        return parse_grid_template_areas(&v).is_some();
    }
    if matches!(
        p.as_str(),
        "grid-column-start" | "grid-column-end" | "grid-row-start" | "grid-row-end"
    ) {
        return parse_grid_line(&v).is_some();
    }
    if matches!(p.as_str(), "grid-column" | "grid-row") {
        return parse_grid_line_shorthand(&v).is_some();
    }
    if p == "grid-area" {
        return parse_grid_area_shorthand(&v).is_some();
    }
    if p == "clip" {
        return v == "auto" || strip_fn(&v, "rect").is_some();
    }
    if p == "float" || p == "clear" {
        return matches!(
            v.as_str(),
            "left" | "right" | "none" | "both" | "inline-start" | "inline-end"
        );
    }
    if p.contains("color") {
        return parse_color(&v).is_some()
            || v == "transparent"
            || v == "currentcolor"
            || v.contains("var(")
            || v.contains("gradient(");
    }
    if matches!(
        p.as_str(),
        "width" | "height" | "min-width" | "max-width" | "min-height" | "max-height"
    ) {
        return parse_length(&v).is_some()
            || matches!(v.as_str(), "auto" | "none")
            || parse_intrinsic_size_keyword(&v).is_some();
    }
    if matches!(p.as_str(), "overflow" | "overflow-x" | "overflow-y") {
        let tokens = split_value_tokens(&v);
        return match tokens.as_slice() {
            [one] => parse_overflow_keyword(one).is_some(),
            [x, y] if p == "overflow" => {
                parse_overflow_keyword(x).is_some() && parse_overflow_keyword(y).is_some()
            }
            _ => false,
        };
    }
    if p == "opacity" {
        return parse_opacity_value(&v).is_some() || v.contains("var(");
    }
    if matches!(p.as_str(), "transform" | "-webkit-transform") {
        return parse_transform_value(&v).is_some() || v.contains("var(");
    }
    if p.starts_with("animation") {
        return match p.as_str() {
            "animation" => parse_animation_shorthand(&v).is_some() || v.contains("var("),
            "animation-name" => parse_animation_name_list(&v).is_some() || v.contains("var("),
            "animation-duration" => parse_animation_time_list(&v, false).is_some() || v.contains("var("),
            "animation-delay" => parse_animation_time_list(&v, true).is_some() || v.contains("var("),
            "animation-iteration-count" => {
                parse_animation_iteration_list(&v).is_some() || v.contains("var(")
            }
            "animation-direction" => {
                parse_animation_direction_list(&v).is_some() || v.contains("var(")
            }
            "animation-fill-mode" => parse_animation_fill_list(&v).is_some() || v.contains("var("),
            "animation-timing-function" => {
                parse_animation_timing_list(&v).is_some() || v.contains("var(")
            }
            _ => false,
        };
    }
    if p == "font-size" {
        return v == "larger"
            || v == "smaller"
            || v == "xx-small"
            || v == "x-small"
            || v == "small"
            || v == "medium"
            || v == "large"
            || v == "x-large"
            || v == "xx-large"
            || parse_length(&v).is_some()
            || v.contains("var(");
    }
    if p == "letter-spacing" {
        return v == "normal"
            || parse_length(&v).is_some_and(|l| !css_length_has_percent(&l))
            || v.contains("var(");
    }
    if p == "visibility" {
        return matches!(v.as_str(), "visible" | "hidden" | "collapse");
    }
    if p == "pointer-events" {
        return matches!(
            v.as_str(),
            "auto"
                | "none"
                | "inherit"
                | "initial"
                | "unset"
                | "revert"
                | "revert-layer"
        ) || v.contains("var(");
    }
    if p == "cursor" {
        return parse_cursor_kind(&v).is_some()
            || matches!(
                v.as_str(),
                "inherit" | "initial" | "unset" | "revert" | "revert-layer"
            )
            || v.contains("var(");
    }
    if p == "white-space" {
        if matches!(
            v.as_str(),
            "normal" | "nowrap" | "pre" | "pre-wrap" | "pre-line" | "break-spaces"
        ) {
            return true;
        }
        let tokens = split_value_tokens(&v);
        return tokens.len() == 2
            && matches!(
                tokens[0],
                "collapse" | "preserve" | "preserve-breaks" | "preserve-spaces" | "break-spaces"
            )
            && matches!(tokens[1], "wrap" | "nowrap");
    }
    if p == "text-align" {
        return matches!(
            v.as_str(),
            "left" | "right" | "center" | "justify" | "start" | "end"
        );
    }
    if v.contains("var(") {
        return true;
    }
    if p == "background" {
        let style = ComputedStyle::initial();
        let parent = ComputedStyle::initial();
        let ctx = ResolveCtx {
            parent: &parent,
            root_font_size: 16.0,
            vp: Viewport {
                width: 1280.0,
                height: 800.0,
            },
            el: None,
        };
        for layer in split_top_level_commas(&v) {
            let l = layer.trim();
            if l.is_empty() {
                return false;
            }
            if l == "none" {
                continue;
            }
            let parsed = parse_background_layer(l, &style, &ctx);
            let empty = parsed.url.is_none()
                && parsed.gradient.is_none()
                && parsed.color.is_none()
                && parsed.size.is_none()
                && parsed.repeat.is_none()
                && parsed.position.is_none();
            if empty {
                return false;
            }
        }
        return true;
    }
    if matches!(
        p.as_str(),
        "background-image" | "background-size" | "background-repeat" | "background-position"
    ) {
        if v == "none" {
            return true;
        }
        let style = ComputedStyle::initial();
        let parent = ComputedStyle::initial();
        let ctx = ResolveCtx {
            parent: &parent,
            root_font_size: 16.0,
            vp: Viewport {
                width: 1280.0,
                height: 800.0,
            },
            el: None,
        };
        return match p.as_str() {
            "background-image" => parse_background_image_list(&v, &style, &ctx).is_some(),
            "background-size" => parse_background_size_list(&v, &style, &ctx).is_some(),
            "background-repeat" => parse_background_repeat_list(&v).is_some(),
            _ => parse_background_position_list(&v).is_some(),
        };
    }
    if matches!(p.as_str(), "background-clip" | "-webkit-background-clip") {
        return matches!(
            v.as_str(),
            "border-box" | "padding-box" | "content-box" | "text"
        );
    }
    if matches!(
        p.as_str(),
        "border" | "border-top" | "border-right" | "border-bottom" | "border-left"
            | "border-block" | "border-block-start" | "border-block-end"
            | "border-inline" | "border-inline-start" | "border-inline-end"
    ) {
        let style = ComputedStyle::initial();
        let parent = ComputedStyle::initial();
        let ctx = ResolveCtx {
            parent: &parent,
            root_font_size: 16.0,
            vp: Viewport {
                width: 1280.0,
                height: 800.0,
            },
            el: None,
        };
        let tokens = parse_border_side_tokens(&v, &style, &ctx);
        return tokens.style.is_some() || tokens.width.is_some() || tokens.color.is_some();
    }
    if matches!(p.as_str(), "border-width" | "border-style") {
        let tokens = split_value_tokens(&v);
        if !(1..=4).contains(&tokens.len()) {
            return false;
        }
        let style = ComputedStyle::initial();
        let parent = ComputedStyle::initial();
        let ctx = ResolveCtx {
            parent: &parent,
            root_font_size: 16.0,
            vp: Viewport {
                width: 1280.0,
                height: 800.0,
            },
            el: None,
        };
        return tokens.iter().all(|t| {
            if p == "border-width" {
                parse_border_width_token(t, &style, &ctx).is_some()
            } else {
                parse_border_style_token(t).is_some()
            }
        });
    }
    if p == "border-radius" {
        let tokens: Vec<&str> = split_value_tokens(&v)
            .into_iter()
            .filter(|t| *t != "/")
            .collect();
        return !tokens.is_empty()
            && tokens.len() <= 4
            && tokens.iter().all(|t| parse_length(t).is_some());
    }
    if p == "border-spacing" {
        let tokens = split_value_tokens(&v);
        return matches!(tokens.len(), 1 | 2)
            && tokens.iter().all(|t| parse_length(t).is_some());
    }
    if let Some((_, kind)) = border_longhand_target(p.as_str()) {
        if kind == "width" {
            let style = ComputedStyle::initial();
            let parent = ComputedStyle::initial();
            let ctx = ResolveCtx {
                parent: &parent,
                root_font_size: 16.0,
                vp: Viewport {
                    width: 1280.0,
                    height: 800.0,
                },
                el: None,
            };
            return parse_border_width_token(&v, &style, &ctx).is_some();
        }
        if kind == "style" {
            return parse_border_style_token(&v).is_some();
        }
    }
    if p == "text-transform" {
        return matches!(
            v.as_str(),
            "none" | "capitalize" | "uppercase" | "lowercase" | "full-width" | "full-size-kana"
        );
    }
    if p == "text-decoration" || p == "text-decoration-line" {
        let tokens = split_value_tokens(&v);
        return !tokens.is_empty()
            && tokens.iter().all(|t| {
                matches!(
                    *t,
                    "none"
                        | "underline"
                        | "overline"
                        | "line-through"
                        | "blink"
                        | "solid"
                        | "double"
                        | "dotted"
                        | "dashed"
                        | "wavy"
                ) || parse_color(t).is_some()
                    || parse_length(t).is_some()
            });
    }
    if p == "vertical-align" {
        return matches!(
            v.as_str(),
            "baseline"
                | "sub"
                | "super"
                | "text-top"
                | "text-bottom"
                | "middle"
                | "top"
                | "bottom"
        ) || parse_length(&v).is_some();
    }
    if p == "flex" {
        return parse_flex_shorthand(&v).is_some();
    }
    if matches!(p.as_str(), "flex-grow" | "flex-shrink") {
        return parse_flex_factor_token(&v).is_some();
    }
    if p == "flex-basis" {
        return parse_flex_basis_token(&v).is_some();
    }
    if p == "font-style" {
        return matches!(v.as_str(), "normal" | "italic" | "oblique");
    }
    if p == "font-weight" {
        return matches!(v.as_str(), "normal" | "bold" | "bolder" | "lighter")
            || parse_number(&v).is_some_and(|n| (1.0..=1000.0).contains(&n));
    }
    if p == "line-height" {
        return v == "normal"
            || parse_number(&v).is_some_and(|n| n.is_finite() && n >= 0.0)
            || parse_length(&v).is_some_and(|l| !length_is_negative(&l));
    }
    if p == "font" {
        if matches!(
            v.as_str(),
            "caption" | "icon" | "menu" | "message-box" | "small-caption" | "status-bar"
        ) {
            return true;
        }
        let tokens = split_value_tokens_quoted(&v);
        let mut i = 0usize;
        while i < tokens.len() {
            let tok = tokens[i].trim();
            let tl = tok.to_ascii_lowercase();
            if matches!(
                tl.as_str(),
                "italic"
                    | "oblique"
                    | "bold"
                    | "bolder"
                    | "lighter"
                    | "normal"
                    | "small-caps"
                    | "all-small-caps"
                    | "petite-caps"
                    | "all-petite-caps"
                    | "unicase"
                    | "titling-caps"
            ) || tl
                .parse::<f32>()
                .is_ok_and(|w| (100.0..=900.0).contains(&w))
            {
                i += 1;
                continue;
            }
            let (size_part, lh_inline) = match tok.split_once('/') {
                Some((a, b)) => (a.to_string(), Some(b.to_string())),
                None => (tok.to_string(), None),
            };
            let sp = size_part.trim().to_ascii_lowercase();
            let size_ok = matches!(
                sp.as_str(),
                "xx-small"
                    | "x-small"
                    | "small"
                    | "medium"
                    | "large"
                    | "x-large"
                    | "xx-large"
                    | "smaller"
                    | "larger"
            ) || parse_length(&sp).is_some();
            if !size_ok {
                return false;
            }
            let lh_valid = |lh: &str| {
                let l = lh.trim().to_ascii_lowercase();
                l == "normal"
                    || parse_number(&l).is_some_and(|n| n.is_finite() && n >= 0.0)
                    || parse_length(&l).is_some()
            };
            let mut next = i + 1;
            if let Some(lh) = lh_inline {
                if !lh_valid(&lh) {
                    return false;
                }
            } else if next < tokens.len() && tokens[next].trim() == "/" {
                next += 1;
                if next >= tokens.len() || !lh_valid(&tokens[next]) {
                    return false;
                }
                next += 1;
            }
            return next < tokens.len();
        }
        return false;
    }
    if matches!(
        p.as_str(),
        "margin" | "margin-inline" | "margin-block" | "padding" | "padding-inline"
            | "padding-block" | "inset" | "inset-inline" | "inset-block"
    ) {
        let tokens = split_value_tokens(&v);
        let is_margin = p.starts_with("margin") || p.starts_with("inset");
        let max_tokens = if matches!(p.as_str(), "margin" | "padding" | "inset") {
            4
        } else {
            2
        };
        return (1..=max_tokens).contains(&tokens.len())
            && tokens.iter().all(|t| {
                parse_length(t).is_some() || (is_margin && t.eq_ignore_ascii_case("auto"))
            });
    }
    if matches!(
        p.as_str(),
        "margin-top"
            | "margin-right"
            | "margin-bottom"
            | "margin-left"
            | "margin-inline-start"
            | "margin-inline-end"
            | "margin-block-start"
            | "margin-block-end"
            | "inset-inline-start"
            | "inset-inline-end"
            | "inset-block-start"
            | "inset-block-end"
            | "top"
            | "right"
            | "bottom"
            | "left"
    ) {
        return parse_length(&v).is_some() || v == "auto";
    }
    if matches!(
        p.as_str(),
        "padding-top"
            | "padding-right"
            | "padding-bottom"
            | "padding-left"
            | "padding-inline-start"
            | "padding-inline-end"
            | "padding-block-start"
            | "padding-block-end"
    ) {
        return parse_length(&v).is_some();
    }
    if matches!(p.as_str(), "gap" | "row-gap" | "column-gap") {
        let tokens = split_value_tokens(&v);
        return matches!(tokens.len(), 1 | 2)
            && tokens.iter().all(|t| parse_length(t).is_some());
    }
    if p == "aspect-ratio" {
        let t = v.trim();
        if t == "auto" {
            return true;
        }
        let t = t.strip_prefix("auto").map(str::trim).unwrap_or(t);
        if let Some((a, b)) = t.split_once('/') {
            return parse_number(a.trim()).is_some_and(|x| x > 0.0)
                && parse_number(b.trim()).is_some_and(|y| y > 0.0);
        }
        return parse_number(t).is_some_and(|x| x > 0.0);
    }
    if p == "object-fit" {
        return parse_object_fit(&v).is_some();
    }
    if p == "object-position" {
        return parse_background_position_value(&v).is_some();
    }
    if p == "transform-origin" {
        let tokens = split_value_tokens(&v);
        return matches!(tokens.len(), 1..=3)
            && (tokens.len() < 3 || parse_length(tokens[2]).is_some())
            && parse_background_position_value(&tokens[..tokens.len().min(2)].join(" ")).is_some();
    }
    if p == "transition" || p.starts_with("transition-") || p == "-webkit-transition"
        || p.starts_with("-webkit-transition-")
    {
        return match p.as_str() {
            "transition" | "-webkit-transition" => parse_transition_shorthand(&v).is_some(),
            "transition-property" | "-webkit-transition-property" => {
                parse_transition_property_list(&v).is_some()
            }
            "transition-duration" | "-webkit-transition-duration" => {
                parse_transition_time_list(&v, false).is_some()
            }
            "transition-delay" | "-webkit-transition-delay" => {
                parse_transition_time_list(&v, true).is_some()
            }
            "transition-timing-function" | "-webkit-transition-timing-function" => {
                parse_transition_timing_list(&v).is_some()
            }
            _ => false,
        };
    }
    if p == "text-overflow" {
        return parse_text_overflow(&v).is_some();
    }
    if matches!(
        p.as_str(),
        "user-select" | "-webkit-user-select" | "-moz-user-select" | "-ms-user-select"
    ) {
        return parse_user_select(&v).is_some();
    }
    if matches!(p.as_str(), "appearance" | "-webkit-appearance" | "-moz-appearance") {
        return parse_appearance(&v).is_some();
    }
    if p == "touch-action" {
        return parse_touch_action(&v).is_some();
    }
    if p == "will-change" {
        return parse_will_change(&v).is_some();
    }
    if p == "text-wrap" {
        let tokens = split_value_tokens(&v);
        return (1..=2).contains(&tokens.len())
            && tokens.iter().all(|t| {
                matches!(
                    t.trim(),
                    "wrap" | "nowrap" | "balance" | "pretty" | "stable"
                )
            });
    }
    if matches!(p.as_str(), "font-variant" | "font-variant-caps") {
        return parse_font_variant_tokens(&v).is_some();
    }
    if matches!(p.as_str(), "counter-reset" | "counter-increment" | "counter-set") {
        return parse_counter_list(&v, 0).is_some();
    }
    if matches!(
        p.as_str(),
        "text-size-adjust" | "-webkit-text-size-adjust"
    ) {
        return parse_text_size_adjust(&v).is_some();
    }
    if matches!(p.as_str(), "line-clamp" | "-webkit-line-clamp") {
        return parse_line_clamp(&v).is_some();
    }
    if matches!(p.as_str(), "word-break") {
        return matches!(v.as_str(), "normal" | "break-all" | "keep-all" | "break-word");
    }
    if matches!(p.as_str(), "overflow-wrap" | "word-wrap") {
        return matches!(v.as_str(), "normal" | "break-word" | "anywhere");
    }
    if matches!(p.as_str(), "align-content" | "justify-content" | "justify-items" | "justify-self") {
        return v == "auto"
            || v == "normal"
            || v == "legacy"
            || parse_justify_token(&v).is_some();
    }
    if matches!(p.as_str(), "align-items" | "align-self") {
        return p == "align-self" && v == "auto" || parse_align_items_token(&v).is_some();
    }
    if matches!(p.as_str(), "place-items" | "place-content" | "place-self") {
        let tokens = split_value_tokens(&v);
        return matches!(tokens.len(), 1 | 2)
            && tokens.iter().all(|t| {
                parse_justify_token(t).is_some() || parse_align_items_token(t).is_some()
            });
    }
    if p == "content" {
        return matches!(v.as_str(), "none" | "normal")
            || v.starts_with('"')
            || v.starts_with('\'')
            || v.contains("attr(")
            || v.contains("counter(")
            || v.contains("counters(")
            || v.ends_with("quote");
    }
    if p == "-webkit-text-fill-color" {
        return resolve_color_for_supports(&v);
    }
    if p == "all" {
        return matches!(
            v.as_str(),
            "inherit" | "initial" | "unset" | "revert" | "revert-layer"
        );
    }
    true
}

fn length_is_negative(len: &Length) -> bool {
    match len {
        Length::Px(v) | Length::Em(v) | Length::Rem(v) | Length::Percent(v)
        | Length::Vw(v) | Length::Vh(v) | Length::Vmin(v) | Length::Vmax(v) => *v < 0.0,
        _ => false,
    }
}

fn resolve_color_for_supports(v: &str) -> bool {
    parse_color(v).is_some() || v == "currentcolor" || v == "transparent"
}

fn selector_supports_valid(inner: &str) -> bool {
    let text = inner.trim();
    if text.is_empty() {
        return false;
    }
    let mut any = false;
    for part in split_top_level_commas(text) {
        let p = part.trim();
        if p.is_empty() {
            return false;
        }
        match parse_selector_text(p, 0) {
            Some(_) => any = true,
            None => {
                // Syntax-only acceptance for ignored pseudo-elements
                // (`::placeholder`, `::marker`, `::selection`, ...).
                if let Some((base, pe)) = p.split_once("::") {
                    if !pe.contains("::") && base.contains("::") == false {
                        let name = pe
                            .split(|c: char| c == '(' || c.is_whitespace())
                            .next()
                            .unwrap_or("");
                        let base_ok = base.trim().is_empty()
                            || matches!(parse_selector_text(base.trim(), 0), Some(s) if s.pseudo == Pseudo::None);
                        if base_ok
                            && pseudo_element_legacy_name(&name.to_ascii_lowercase())
                        {
                            any = true;
                            continue;
                        }
                    }
                }
                return false;
            }
        }
    }
    any
}

const MAX_SUPPORTS_DEPTH: usize = 32;

fn supports_condition_matches(cond: &str) -> bool {
    supports_condition_matches_at_depth(cond, 0).unwrap_or(false)
}

fn supports_condition_matches_at_depth(cond: &str, depth: usize) -> Option<bool> {
    if depth > MAX_SUPPORTS_DEPTH {
        return None;
    }
    let s = cond.trim();
    if s.is_empty() {
        return Some(false);
    }
    if let Some(inner) = strip_balanced_fn(s, "selector") {
        return Some(selector_supports_valid(inner));
    }
    if let Some(inner) = strip_outer_parens(s) {
        let inner_trim = inner.trim();
        if let Some(sel_inner) = strip_balanced_fn(inner_trim, "selector") {
            return Some(selector_supports_valid(sel_inner));
        }
        if inner_trim.starts_with('(')
            || inner_trim.starts_with('[')
            || inner_trim
                .get(..4)
                .map(|p| p.eq_ignore_ascii_case("not "))
                .unwrap_or(false)
            || split_top_level_keyword(inner_trim, "and").is_some()
            || split_top_level_keyword(inner_trim, "or").is_some()
        {
            return supports_condition_matches_at_depth(inner_trim, depth + 1);
        }
        return Some(supports_decl_matches(inner_trim));
    }
    if let Some(parts) = split_top_level_keyword(s, "or") {
        let mut unknown = false;
        for part in parts {
            match supports_condition_matches_at_depth(part, depth + 1) {
                Some(true) => return Some(true),
                Some(false) => {}
                None => unknown = true,
            }
        }
        return if unknown { None } else { Some(false) };
    }
    if let Some(parts) = split_top_level_keyword(s, "and") {
        let mut unknown = false;
        for part in parts {
            match supports_condition_matches_at_depth(part, depth + 1) {
                Some(false) => return Some(false),
                Some(true) => {}
                None => unknown = true,
            }
        }
        return if unknown { None } else { Some(true) };
    }
    if s.len() >= 4 && s[..4].eq_ignore_ascii_case("not ") {
        return supports_condition_matches_at_depth(&s[4..], depth + 1).map(|v| !v);
    }
    if s.to_ascii_lowercase().starts_with("selector(") {
        return Some(false);
    }
    Some(false)
}

fn valid_layer_name(raw: &str) -> bool {
    let raw = raw.trim();
    !raw.is_empty()
        && raw.split('.').all(|seg| {
            !seg.is_empty()
                && seg
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                && !seg.chars().next().unwrap().is_ascii_digit()
        })
}

/// Register `full` plus every dot-separated parent prefix in first-seen
/// order and return the index of the full layer name.
fn register_layer_full(sheet: &mut StyleSheet, full: &str) -> usize {
    let mut acc = String::new();
    let mut idx = 0usize;
    for (i, seg) in full.split('.').enumerate() {
        if i > 0 {
            acc.push('.');
        }
        acc.push_str(seg);
        if let Some(pos) = sheet.layers.iter().position(|n| n == &acc) {
            idx = pos;
        } else {
            sheet.layers.push(acc.clone());
            idx = sheet.layers.len() - 1;
        }
    }
    idx
}

fn register_named_layer(sheet: &mut StyleSheet, prefix: &str, raw: &str) -> Option<usize> {
    let raw = raw.trim();
    if !valid_layer_name(raw) {
        return None;
    }
    let full = if prefix.is_empty() {
        raw.to_string()
    } else {
        format!("{prefix}.{raw}")
    };
    Some(register_layer_full(sheet, &full))
}

fn register_anonymous_layer(sheet: &mut StyleSheet, prefix: &str) -> usize {
    // A NUL byte cannot appear in an authored ident, so generated names are
    // unique yet still carry their parent prefix.
    let anon = format!("\0anon{}", sheet.layers.len());
    let full = if prefix.is_empty() {
        anon
    } else {
        format!("{prefix}.{anon}")
    };
    register_layer_full(sheet, &full)
}

fn parse_css_block(
    css: &str,
    sheet: &mut StyleSheet,
    order: &mut usize,
    vp: Viewport,
    depth: usize,
    layer: Option<usize>,
    layer_prefix: &str,
) {
    if depth > 16 {
        return;
    }
    let mut pos = 0usize;
    while pos < css.len() {
        while let Some(ch) = css[pos..].chars().next() {
            if ch.is_whitespace() {
                pos += ch.len_utf8();
            } else {
                break;
            }
        }
        if pos >= css.len() {
            break;
        }
        let start = pos;
        let mut quote: Option<char> = None;
        let mut escaped = false;
        let mut paren = 0i32;
        let mut bracket = 0i32;
        let mut delim: Option<(usize, char)> = None;
        for (rel, ch) in css[pos..].char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            if let Some(q) = quote {
                if ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                }
                continue;
            }
            match ch {
                '\\' => escaped = true,
                '"' | '\'' => quote = Some(ch),
                '(' => paren += 1,
                ')' => paren = (paren - 1).max(0),
                '[' => bracket += 1,
                ']' => bracket = (bracket - 1).max(0),
                '{' if paren == 0 && bracket == 0 => {
                    delim = Some((pos + rel, '{'));
                    break;
                }
                ';' if paren == 0 && bracket == 0 => {
                    delim = Some((pos + rel, ';'));
                    break;
                }
                '}' if paren == 0 && bracket == 0 => {
                    delim = Some((pos + rel, '}'));
                    break;
                }
                _ => {}
            }
        }
        let Some((delim_pos, delim_ch)) = delim else {
            break;
        };
        if delim_ch != '{' {
            // Statement at-rule or stray terminator.
            if delim_ch == ';' {
                let stmt = css[start..delim_pos].trim();
                let lower = stmt.to_ascii_lowercase();
                if lower.starts_with("@layer")
                    && stmt[6..]
                        .chars()
                        .next()
                        .map_or(true, |c| c.is_whitespace())
                {
                    for name in split_top_level_commas(stmt[6..].trim()) {
                        register_named_layer(sheet, layer_prefix, name);
                    }
                }
            }
            pos = delim_pos + 1;
            continue;
        }
        let prelude = css[start..delim_pos].trim();
        let Some(close_pos) = find_matching_brace(css, delim_pos) else {
            break;
        };
        let inner = &css[delim_pos + 1..close_pos];
        pos = close_pos + 1;
        if prelude.is_empty() {
            continue;
        }
        if prelude.starts_with('@') {
            let lower = prelude.to_ascii_lowercase();
            if lower.starts_with("@media")
                && prelude[6..]
                    .chars()
                    .next()
                    .map_or(true, |c| c.is_whitespace() || c == '(')
            {
                let cond = prelude[6..].trim();
                if media_query_matches(cond, vp) {
                    parse_css_block(inner, sheet, order, vp, depth + 1, layer, layer_prefix);
                }
            } else if lower.starts_with("@supports")
                && prelude[9..]
                    .chars()
                    .next()
                    .map_or(true, |c| c.is_whitespace() || c == '(')
            {
                let cond = prelude[9..].trim();
                if supports_condition_matches(cond) {
                    parse_css_block(inner, sheet, order, vp, depth + 1, layer, layer_prefix);
                }
            } else if lower.starts_with("@layer")
                && prelude[6..]
                    .chars()
                    .next()
                    .map_or(true, |c| c.is_whitespace())
            {
                let raw = prelude[6..].trim();
                if raw.is_empty() {
                    let idx = register_anonymous_layer(sheet, layer_prefix);
                    let full = sheet.layers[idx].clone();
                    parse_css_block(inner, sheet, order, vp, depth + 1, Some(idx), &full);
                } else if valid_layer_name(raw) {
                    if let Some(idx) = register_named_layer(sheet, layer_prefix, raw) {
                        let full = sheet.layers[idx].clone();
                        parse_css_block(inner, sheet, order, vp, depth + 1, Some(idx), &full);
                    }
                }
            } else if lower.starts_with("@font-face")
                && prelude[10..]
                    .chars()
                    .next()
                    .map_or(true, |c| c.is_whitespace())
            {
                parse_font_face_block(inner, sheet);
            } else if (lower.starts_with("@keyframes")
                && prelude[10..]
                    .chars()
                    .next()
                    .map_or(true, |c| c.is_whitespace()))
                || (lower.starts_with("@-webkit-keyframes")
                    && prelude[18..]
                        .chars()
                        .next()
                        .map_or(true, |c| c.is_whitespace()))
                || (lower.starts_with("@-moz-keyframes")
                    && prelude[15..]
                        .chars()
                        .next()
                        .map_or(true, |c| c.is_whitespace()))
            {
                let raw_name = if lower.starts_with("@keyframes") {
                    prelude[10..].trim()
                } else if lower.starts_with("@-webkit-keyframes") {
                    prelude[18..].trim()
                } else {
                    prelude[15..].trim()
                };
                if let Some(name) = parse_keyframes_name(raw_name) {
                    parse_keyframes_block(inner, &name, sheet);
                }
            }
            // @page, @container, @import, @charset, @property and unknown
            // at-rules are skipped without swallowing following rules.
            continue;
        }
        let declarations = parse_declarations(inner);
        if declarations.is_empty() {
            continue;
        }
        for selector_text in split_top_level_commas(prelude) {
            let selector_text = selector_text.trim();
            if selector_text.is_empty() {
                continue;
            }
            if let Some(selector) = Selector::parse(selector_text) {
                let specificity = selector.specificity();
                sheet.rules.push(Rule {
                    selector,
                    specificity,
                    order: *order,
                    declarations: declarations.clone(),
                    layer,
                });
                *order += 1;
            }
        }
    }
}

fn media_length(value: &str) -> Option<f32> {
    let v = value.trim().to_ascii_lowercase();
    if let Some(n) = v.strip_suffix("px") {
        parse_number(n)
    } else if let Some(n) = v.strip_suffix("rem") {
        parse_number(n).map(|x| x * 16.0)
    } else if let Some(n) = v.strip_suffix("em") {
        parse_number(n).map(|x| x * 16.0)
    } else if let Some(n) = v.strip_suffix("pt") {
        parse_number(n).map(|x| x * 4.0 / 3.0)
    } else if let Some(n) = v.strip_suffix("in") {
        parse_number(n).map(|x| x * 96.0)
    } else if let Some(n) = v.strip_suffix("cm") {
        parse_number(n).map(|x| x * 96.0 / 2.54)
    } else if let Some(n) = v.strip_suffix("mm") {
        parse_number(n).map(|x| x * 96.0 / 25.4)
    } else if let Some(n) = v.strip_suffix('q') {
        parse_number(n).map(|x| x * 96.0 / 101.6)
    } else {
        parse_number(&v)
    }
}

fn media_ratio(value: &str) -> Option<f32> {
    let v = value.trim();
    if let Some((a, b)) = v.split_once('/') {
        let x = parse_number(a.trim())?;
        let y = parse_number(b.trim())?;
        if x > 0.0 && y > 0.0 {
            Some(x / y)
        } else {
            None
        }
    } else {
        parse_number(v).filter(|x| *x > 0.0)
    }
}

fn compare_media_dim(op: &str, actual: f32, expected: f32) -> bool {
    match op {
        ">=" => actual >= expected - 0.01,
        "<=" => actual <= expected + 0.01,
        ">" => actual > expected + 0.01,
        "<" => actual < expected - 0.01,
        "=" | "==" => (actual - expected).abs() < 0.5,
        _ => true,
    }
}

fn media_feature_matches(feature: &str, vp: Viewport) -> bool {
    let f = feature.trim();
    if f.is_empty() {
        return true;
    }
    if let Some((name, value)) = f.split_once(':') {
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim().to_ascii_lowercase();
        return match name.as_str() {
            "max-width" | "max-device-width" => {
                media_length(&value).map_or(true, |v| vp.width <= v + 0.01)
            }
            "min-width" | "min-device-width" => {
                media_length(&value).map_or(true, |v| vp.width >= v - 0.01)
            }
            "width" | "device-width" => {
                media_length(&value).map_or(true, |v| (vp.width - v).abs() < 0.5)
            }
            "max-height" | "max-device-height" => {
                media_length(&value).map_or(true, |v| vp.height <= v + 0.01)
            }
            "min-height" | "min-device-height" => {
                media_length(&value).map_or(true, |v| vp.height >= v - 0.01)
            }
            "height" | "device-height" => {
                media_length(&value).map_or(true, |v| (vp.height - v).abs() < 0.5)
            }
            "orientation" => match value.as_str() {
                "landscape" => vp.width >= vp.height,
                "portrait" => vp.width < vp.height,
                _ => true,
            },
            "aspect-ratio" => media_ratio(&value)
                .map_or(true, |r| ((vp.width / vp.height.max(1.0)) - r).abs() < 0.02),
            "min-aspect-ratio" => {
                media_ratio(&value).map_or(true, |r| vp.width / vp.height.max(1.0) >= r)
            }
            "max-aspect-ratio" => {
                media_ratio(&value).map_or(true, |r| vp.width / vp.height.max(1.0) <= r)
            }
            "prefers-color-scheme" => value == "light",
            "prefers-reduced-motion" => value == "no-preference",
            "prefers-contrast" => value == "no-preference",
            "hover" | "any-hover" => value == "hover",
            "pointer" | "any-pointer" => matches!(value.as_str(), "fine" | "coarse"),
            "grid" => value == "0",
            "color" => value != "0",
            "min-resolution" | "max-resolution" | "resolution" => true,
            "min-color" | "max-color" | "color-index" => true,
            _ => true,
        };
    }
    // Range syntax: `(width >= 600px)`, `(600px <= width)`, or chained
    // `(400px <= width <= 900px)`.
    if let Some(res) = media_range_matches(f, vp) {
        return res;
    }
    // Boolean media feature, e.g. `(color)` / `(hover)`.
    true
}

fn media_feature_actual(name: &str, vp: Viewport) -> Option<f32> {
    match name {
        "width" | "device-width" => Some(vp.width),
        "height" | "device-height" => Some(vp.height),
        "aspect-ratio" | "device-aspect-ratio" => Some(vp.width / vp.height.max(1.0)),
        _ => None,
    }
}

fn media_operand_value(feature: &str, token: &str) -> Option<f32> {
    if feature.contains("aspect-ratio") {
        media_ratio(token)
    } else {
        media_length(token)
    }
}

fn reverse_media_op(op: &str) -> &str {
    match op {
        ">=" => "<=",
        "<=" => ">=",
        ">" => "<",
        "<" => ">",
        other => other,
    }
}

fn media_range_matches(f: &str, vp: Viewport) -> Option<bool> {
    let mut operands: Vec<String> = Vec::new();
    let mut ops: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut i = 0usize;
    while i < f.len() {
        let ch = f[i..].chars().next()?;
        if matches!(ch, '<' | '>' | '=') {
            operands.push(current.trim().to_string());
            current.clear();
            let start = i;
            i += ch.len_utf8();
            while i < f.len() {
                let c = f[i..].chars().next()?;
                if matches!(c, '<' | '>' | '=') {
                    i += c.len_utf8();
                } else {
                    break;
                }
            }
            ops.push(f[start..i].trim().to_string());
            continue;
        }
        current.push(ch);
        i += ch.len_utf8();
    }
    operands.push(current.trim().to_string());
    if ops.is_empty() {
        return None;
    }
    if operands.len() != ops.len() + 1 {
        return Some(false);
    }
    let mut recognized = false;
    for idx in 0..ops.len() {
        let op = ops[idx].as_str();
        if !matches!(op, "<" | ">" | "<=" | ">=" | "=" | "==") {
            return Some(false);
        }
        let lhs = operands[idx].trim();
        let rhs = operands[idx + 1].trim();
        if lhs.is_empty() || rhs.is_empty() {
            return Some(false);
        }
        let lhs_lc = lhs.to_ascii_lowercase();
        let rhs_lc = rhs.to_ascii_lowercase();
        if let Some(actual) = media_feature_actual(&lhs_lc, vp) {
            let expected = media_operand_value(&lhs_lc, rhs)?;
            recognized = true;
            if !compare_media_dim(op, actual, expected) {
                return Some(false);
            }
        } else if let Some(actual) = media_feature_actual(&rhs_lc, vp) {
            let expected = media_operand_value(&rhs_lc, lhs)?;
            recognized = true;
            if !compare_media_dim(reverse_media_op(op), actual, expected) {
                return Some(false);
            }
        } else {
            return None;
        }
    }
    if recognized {
        Some(true)
    } else {
        None
    }
}

fn media_query_matches(query: &str, vp: Viewport) -> bool {
    split_top_level_commas(query)
        .iter()
        .any(|alt| media_alt_matches(alt, vp))
}

fn starts_with_keyword_ci<'a>(s: &'a str, kw: &str) -> Option<&'a str> {
    let t = s.trim_start();
    if t.len() < kw.len() || !t.as_bytes()[..kw.len()].eq_ignore_ascii_case(kw.as_bytes()) {
        return None;
    }
    let rest = &t[kw.len()..];
    if rest.is_empty() || rest.chars().next().is_some_and(|c| c.is_whitespace()) {
        Some(rest.trim_start())
    } else {
        None
    }
}

const MAX_MEDIA_DEPTH: usize = 32;

fn media_condition_matches(cond: &str, vp: Viewport) -> bool {
    media_condition_matches_at_depth(cond, vp, 0).unwrap_or(false)
}

fn media_condition_matches_at_depth(cond: &str, vp: Viewport, depth: usize) -> Option<bool> {
    if depth > MAX_MEDIA_DEPTH {
        return None;
    }
    let s = cond.trim();
    if s.is_empty() {
        return Some(true);
    }
    if let Some(parts) = split_top_level_keyword(s, "or") {
        let mut unknown = false;
        for part in parts {
            match media_condition_matches_at_depth(part, vp, depth + 1) {
                Some(true) => return Some(true),
                Some(false) => {}
                None => unknown = true,
            }
        }
        return if unknown { None } else { Some(false) };
    }
    if let Some(parts) = split_top_level_keyword(s, "and") {
        let mut unknown = false;
        for part in parts {
            match media_condition_matches_at_depth(part, vp, depth + 1) {
                Some(false) => return Some(false),
                Some(true) => {}
                None => unknown = true,
            }
        }
        return if unknown { None } else { Some(true) };
    }
    if let Some(rest) = starts_with_keyword_ci(s, "not") {
        return media_condition_matches_at_depth(rest, vp, depth + 1).map(|v| !v);
    }
    if let Some(inner) = strip_outer_parens(s) {
        let t = inner.trim();
        if t.starts_with('(')
            || starts_with_keyword_ci(t, "not").is_some()
            || split_top_level_keyword(t, "and").is_some()
            || split_top_level_keyword(t, "or").is_some()
        {
            return media_condition_matches_at_depth(t, vp, depth + 1);
        }
        return Some(media_feature_matches(t, vp));
    }
    Some(media_feature_matches(s, vp))
}

fn media_alt_matches(query: &str, vp: Viewport) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return true;
    }
    let mut negate = false;
    let mut rest = q;
    if let Some(r) = starts_with_keyword_ci(rest, "not") {
        // `not screen ...` negates the whole media query; `not (feature)`
        // is a media condition and participates in and/or precedence.
        if !r.trim_start().starts_with('(') {
            negate = true;
            rest = r;
        }
    }
    if let Some(r) = starts_with_keyword_ci(rest, "only") {
        rest = r;
    }
    rest = rest.trim_start();
    let condition_only = rest.starts_with('(')
        || starts_with_keyword_ci(rest, "not")
            .map_or(false, |r| r.trim_start().starts_with('('));
    let mut ok = true;
    if !condition_only && !rest.is_empty() && !rest.starts_with('(') {
        let end = rest
            .char_indices()
            .find(|(_, c)| c.is_whitespace() || *c == '(')
            .map(|(i, _)| i)
            .unwrap_or(rest.len());
        let ty = rest[..end].to_ascii_lowercase();
        match ty.as_str() {
            "screen" | "all" => {}
            "print" | "speech" => ok = false,
            _ => ok = false,
        }
        rest = rest[end..].trim_start();
        if let Some(r) = starts_with_keyword_ci(rest, "and") {
            rest = r;
        } else if let Some(r) = starts_with_keyword_ci(rest, "or") {
            rest = r;
        }
    }
    if ok && !rest.trim().is_empty() {
        ok = media_condition_matches(rest.trim(), vp);
    }
    if negate {
        !ok
    } else {
        ok
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxShadow {
    pub offset_x: f32,
    pub offset_y: f32,
    /// Blur radius in px, clamped to >= 0.
    pub blur: f32,
    /// Spread radius in px; may be negative.
    pub spread: f32,
    pub color: Color,
    pub inset: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextShadow {
    pub offset_x: f32,
    pub offset_y: f32,
    /// Blur radius in px, clamped to >= 0.
    pub blur: f32,
    pub color: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectFit {
    Fill,
    Contain,
    Cover,
    None,
    ScaleDown,
}

impl Default for ObjectFit {
    fn default() -> Self {
        ObjectFit::Fill
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextOverflow {
    Clip,
    Ellipsis,
}

impl Default for TextOverflow {
    fn default() -> Self {
        TextOverflow::Clip
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserSelect {
    Auto,
    Text,
    None,
    All,
    Contain,
}

impl Default for UserSelect {
    fn default() -> Self {
        UserSelect::Auto
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    Auto,
    None,
    Textfield,
    Button,
    MenulistButton,
    Checkbox,
    Radio,
    Searchfield,
    Textarea,
    PushButton,
    SliderHorizontal,
    SquareButton,
    ProgressBar,
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance::Auto
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchAction {
    Auto,
    None,
    Manipulation,
    PanX,
    PanY,
    PanLeft,
    PanRight,
    PanUp,
    PanDown,
    PinchZoom,
    DoubleTapZoom,
}

impl Default for TouchAction {
    fn default() -> Self {
        TouchAction::Auto
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextWrap {
    Wrap,
    Nowrap,
    Balance,
    Pretty,
    Stable,
}

impl Default for TextWrap {
    fn default() -> Self {
        TextWrap::Wrap
    }
}

/// One parsed `filter` function in authored order. `drop_shadow` on
/// `ComputedStyle` continues to mirror the first `DropShadow` entry.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterFunction {
    Blur(f32),
    Brightness(f32),
    Contrast(f32),
    Grayscale(f32),
    HueRotate(f32),
    Invert(f32),
    Opacity(f32),
    Saturate(f32),
    Sepia(f32),
    DropShadow(TextShadow),
    Url(String),
}

/// A single computed transition entry (parsed for future layout/animation
/// consumption; layout currently ignores it).
#[derive(Debug, Clone, PartialEq)]
pub struct TransitionSpec {
    pub property: String,
    pub duration_ms: f32,
    pub timing: TimingFunction,
    pub delay_ms: f32,
}

#[derive(Debug, Clone)]
pub struct ComputedStyle {
    pub display: Display,
    pub position: Position,
    pub color: Color,
    /// SVG `stroke` paint. `None` = property unset; `none`/`transparent`
    /// resolve to `Some(Color::TRANSPARENT)`.
    pub stroke: Option<Color>,
    /// SVG `fill` paint. `None` = property unset (callers may fall back to
    /// black); `none`/`transparent` resolve to `Some(Color::TRANSPARENT)`.
    pub fill: Option<Color>,
    /// SVG `stroke-width` in px (unitless numbers accepted as px). `None` =
    /// property unset.
    pub stroke_width: Option<f32>,
    /// SVG `stroke-dasharray` dash/gap lengths in px. `None` = unset/`none`.
    /// Inherited.
    pub stroke_dasharray: Option<Vec<f32>>,
    /// SVG `stroke-dashoffset` in px (may be negative). Inherited.
    pub stroke_dashoffset: f32,
    /// SVG circle `r` radius in px. `None` = unset. Not inherited.
    pub r: Option<f32>,
    /// CSS `box-shadow` list. Empty = none/unset. Not inherited.
    pub box_shadows: Vec<BoxShadow>,
    /// CSS `text-shadow` list. Empty = none/unset. Inherited.
    pub text_shadows: Vec<TextShadow>,
    /// First valid `drop-shadow(...)` from `filter`/`-webkit-filter`.
    /// `None` when unset/none/no drop-shadow. Not inherited.
    pub drop_shadow: Option<TextShadow>,
    pub background: Option<Color>,
    pub background_gradient: Option<Gradient>,
    pub background_clip_text: bool,
    pub background_image_url: Option<String>,
    pub background_size: BackgroundSize,
    pub background_repeat: BackgroundRepeat,
    pub background_position: (Length, Length),
    pub background_layers: Vec<BackgroundLayer>,
    pub custom: Vec<(String, String)>,
    pub font_size: f32,
    /// CSS `letter-spacing` in px (may be negative). Inherited.
    pub letter_spacing: f32,
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
    pub font_family: Option<String>,
    pub underline: bool,
    pub strike: bool,
    pub visibility_hidden: bool,
    /// CSS `pointer-events`. Inherited.
    pub pointer_events: PointerEvents,
    pub break_word: bool,
    pub break_all: bool,
    pub aspect_ratio: Option<f32>,
    pub center_blocks: bool,
    pub float: Float,
    pub clear: Clear,
    pub top: Option<Length>,
    pub right: Option<Length>,
    pub bottom: Option<Length>,
    pub left: Option<Length>,
    pub list_style_type: ListStyleType,
    pub list_style_image: Option<String>,
    pub cursor: CursorKind,
    pub text_align: TextAlign,
    pub text_transform: TextTransform,
    pub margin_top: f32,
    pub margin_right: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_left_auto: bool,
    pub margin_right_auto: bool,
    pub padding_top: f32,
    pub padding_right: f32,
    pub padding_bottom: f32,
    pub padding_left: f32,
    pub border_width: f32,
    pub border_color: Color,
    pub border_top_width: f32,
    pub border_right_width: f32,
    pub border_bottom_width: f32,
    pub border_left_width: f32,
    pub border_top_color: Color,
    pub border_right_color: Color,
    pub border_bottom_color: Color,
    pub border_left_color: Color,
    pub border_top_style: BorderStyle,
    pub border_right_style: BorderStyle,
    pub border_bottom_style: BorderStyle,
    pub border_left_style: BorderStyle,
    /// Specified widths (None = unspecified/`auto`, which defaults to medium
    /// once a non-none style is set). Kept so longhand order does not matter.
    pub border_top_width_specified: Option<f32>,
    pub border_right_width_specified: Option<f32>,
    pub border_bottom_width_specified: Option<f32>,
    pub border_left_width_specified: Option<f32>,
    /// Whether the side's border-style was explicitly set (so `none` keeps a
    /// later `border-*-width` at zero, while width-only declarations still map).
    pub border_top_style_set: bool,
    pub border_right_style_set: bool,
    pub border_bottom_style_set: bool,
    pub border_left_style_set: bool,
    pub outline: Outline,
    pub border_radius: Option<Length>,
    pub width: Option<Length>,
    pub width_keyword: Option<IntrinsicSize>,
    pub height: Option<Length>,
    pub min_width: Option<Length>,
    pub min_width_keyword: Option<IntrinsicSize>,
    pub max_width: Option<Length>,
    pub max_width_keyword: Option<IntrinsicSize>,
    pub min_height: Option<Length>,
    pub max_height: Option<Length>,
    pub box_sizing_border: bool,
    pub overflow_x: Overflow,
    pub overflow_y: Overflow,
    pub flex_direction: FlexDirection,
    pub justify_content: JustifyContent,
    pub align_items: AlignItems,
    pub align_self: Option<AlignItems>,
    pub row_gap: f32,
    pub column_gap: f32,
    pub grid_template_columns: GridTemplate,
    pub grid_template_rows: GridTemplate,
    pub grid_column_start: GridLine,
    pub grid_column_end: GridLine,
    pub grid_row_start: GridLine,
    pub grid_row_end: GridLine,
    /// Parsed `grid-template-areas` rows (cell names or `"."`), empty = none.
    pub grid_template_areas: Vec<Vec<String>>,
    pub opacity: f32,
    pub transform: Transform2D,
    /// Ordered CSS transform functions for the exact painting matrix. Empty
    /// when `transform` is `none`/unset. Not inherited.
    pub transform_ops: Vec<TransformOp>,
    /// Parsed CSS `z-index`; `None` means `auto`/unset. Not inherited.
    pub z_index: Option<i32>,
    pub animations: Vec<AnimationSpec>,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    /// `None` means `flex-basis: auto` (or `content`).
    pub flex_basis: Option<Length>,
    pub flex_wrap: FlexWrap,
    pub line_height_mult: f32,
    pub preserve_whitespace: bool,
    pub nowrap: bool,
    pub vertical_align: VerticalAlign,
    pub border_collapse: bool,
    pub border_spacing: Option<(f32, f32)>,
    pub content: Option<String>,
    /// CSS `object-fit` (not inherited).
    pub object_fit: ObjectFit,
    /// CSS `object-position` (not inherited).
    pub object_position: (Length, Length),
    /// CSS `transform-origin` (not inherited).
    pub transform_origin: (Length, Length),
    /// All parsed `filter` functions in order. Empty when unset/none.
    pub filter_functions: Vec<FilterFunction>,
    /// Parsed computed transition list (not inherited; layout ignores).
    pub transitions: Vec<TransitionSpec>,
    /// `transition-property` list (default `all`; not inherited).
    pub transition_properties: Vec<String>,
    /// `transition-duration` list in ms (not inherited).
    pub transition_durations: Vec<f32>,
    /// `transition-delay` list in ms (not inherited).
    pub transition_delays: Vec<f32>,
    /// `transition-timing-function` list (not inherited).
    pub transition_timings: Vec<TimingFunction>,
    /// CSS `text-overflow` (not inherited).
    pub text_overflow: TextOverflow,
    /// CSS `user-select` (inherited).
    pub user_select: UserSelect,
    /// CSS `appearance` (not inherited).
    pub appearance: Appearance,
    /// CSS `touch-action` (not inherited; combinations collapse to the last
    /// parsed value when a single enum cannot represent them).
    pub touch_action: TouchAction,
    /// CSS `will-change` hints (not inherited).
    pub will_change: Vec<String>,
    /// CSS `text-wrap` (inherited).
    pub text_wrap: TextWrap,
    /// CSS `font-variant` keywords (inherited), e.g. `small-caps`.
    pub font_variant: Vec<String>,
    /// CSS `counter-reset` (not inherited).
    pub counter_reset: Vec<(String, i32)>,
    /// CSS `counter-increment` (not inherited).
    pub counter_increment: Vec<(String, i32)>,
    /// CSS `counter-set` (not inherited).
    pub counter_set: Vec<(String, i32)>,
    /// `-webkit-text-size-adjust` percentage (inherited; `None` = auto).
    pub text_size_adjust: Option<f32>,
    /// `-webkit-line-clamp` (not inherited; `None` = none).
    pub line_clamp: Option<u32>,
    /// `align-content` (not inherited).
    pub align_content: Option<JustifyContent>,
    /// `justify-items` (not inherited).
    pub justify_items: Option<JustifyContent>,
    /// `justify-self` (not inherited).
    pub justify_self: Option<JustifyContent>,
    /// Absolute computed `line-height` in px when authored as a length or
    /// percentage (inherited as that computed px value, not as a factor).
    pub line_height_px: Option<f32>,
    anim_names: Vec<String>,
    anim_durations: Vec<f32>,
    anim_delays: Vec<f32>,
    anim_iterations: Vec<f32>,
    anim_directions: Vec<AnimationDirection>,
    anim_fills: Vec<AnimationFill>,
    anim_timings: Vec<TimingFunction>,
    bg_lists: Option<Box<BackgroundLists>>,
}

impl ComputedStyle {
    pub fn initial() -> Self {
        Self {
            display: Display::Inline,
            position: Position::Static,
            color: Color::rgb(26, 26, 26),
            stroke: None,
            fill: None,
            stroke_width: None,
            stroke_dasharray: None,
            stroke_dashoffset: 0.0,
            r: None,
            box_shadows: Vec::new(),
            text_shadows: Vec::new(),
            drop_shadow: None,
            background: None,
            background_gradient: None,
            background_clip_text: false,
            background_image_url: None,
            background_size: BackgroundSize::Auto,
            background_repeat: BackgroundRepeat::Repeat,
            background_position: (Length::Px(0.0), Length::Px(0.0)),
            background_layers: Vec::new(),
            custom: Vec::new(),
            font_size: 16.0,
            letter_spacing: 0.0,
            bold: false,
            italic: false,
            mono: false,
            font_family: None,
            underline: false,
            strike: false,
            visibility_hidden: false,
            pointer_events: PointerEvents::Auto,
            break_word: false,
            break_all: false,
            aspect_ratio: None,
            center_blocks: false,
            float: Float::None,
            clear: Clear::None,
            top: None,
            right: None,
            bottom: None,
            left: None,
            list_style_type: ListStyleType::Disc,
            list_style_image: None,
            cursor: CursorKind::Auto,
            text_align: TextAlign::Left,
            text_transform: TextTransform::None,
            margin_top: 0.0,
            margin_right: 0.0,
            margin_bottom: 0.0,
            margin_left: 0.0,
            margin_left_auto: false,
            margin_right_auto: false,
            padding_top: 0.0,
            padding_right: 0.0,
            padding_bottom: 0.0,
            padding_left: 0.0,
            border_width: 0.0,
            border_color: Color::BLACK,
            border_top_width: 0.0,
            border_right_width: 0.0,
            border_bottom_width: 0.0,
            border_left_width: 0.0,
            border_top_color: Color::BLACK,
            border_right_color: Color::BLACK,
            border_bottom_color: Color::BLACK,
            border_left_color: Color::BLACK,
            border_top_style: BorderStyle::None,
            border_right_style: BorderStyle::None,
            border_bottom_style: BorderStyle::None,
            border_left_style: BorderStyle::None,
            border_top_width_specified: None,
            border_right_width_specified: None,
            border_bottom_width_specified: None,
            border_left_width_specified: None,
            border_top_style_set: false,
            border_right_style_set: false,
            border_bottom_style_set: false,
            border_left_style_set: false,
            outline: Outline::default(),
            border_radius: None,
            width: None,
            width_keyword: None,
            height: None,
            min_width: None,
            min_width_keyword: None,
            max_width: None,
            max_width_keyword: None,
            min_height: None,
            max_height: None,
            box_sizing_border: false,
            overflow_x: Overflow::Visible,
            overflow_y: Overflow::Visible,
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Start,
            align_items: AlignItems::Stretch,
            align_self: None,
            row_gap: 0.0,
            column_gap: 0.0,
            grid_template_columns: GridTemplate::None,
            grid_template_rows: GridTemplate::None,
            grid_column_start: GridLine::Auto,
            grid_column_end: GridLine::Auto,
            grid_row_start: GridLine::Auto,
            grid_row_end: GridLine::Auto,
            grid_template_areas: Vec::new(),
            opacity: 1.0,
            transform: Transform2D::default(),
            transform_ops: Vec::new(),
            z_index: None,
            animations: Vec::new(),
            anim_names: Vec::new(),
            anim_durations: Vec::new(),
            anim_delays: Vec::new(),
            anim_iterations: Vec::new(),
            anim_directions: Vec::new(),
            anim_fills: Vec::new(),
            anim_timings: Vec::new(),
            bg_lists: None,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: None,
            flex_wrap: FlexWrap::NoWrap,
            line_height_mult: 1.5,
            preserve_whitespace: false,
            nowrap: false,
            vertical_align: VerticalAlign::Middle,
            border_collapse: false,
            border_spacing: None,
            content: None,
            object_fit: ObjectFit::Fill,
            object_position: (Length::Percent(50.0), Length::Percent(50.0)),
            transform_origin: (Length::Percent(50.0), Length::Percent(50.0)),
            filter_functions: Vec::new(),
            transitions: Vec::new(),
            transition_properties: vec!["all".to_string()],
            transition_durations: vec![0.0],
            transition_delays: vec![0.0],
            transition_timings: vec![TimingFunction::Ease],
            text_overflow: TextOverflow::Clip,
            user_select: UserSelect::Auto,
            appearance: Appearance::Auto,
            touch_action: TouchAction::Auto,
            will_change: Vec::new(),
            text_wrap: TextWrap::Wrap,
            font_variant: Vec::new(),
            counter_reset: Vec::new(),
            counter_increment: Vec::new(),
            counter_set: Vec::new(),
            text_size_adjust: None,
            line_clamp: None,
            align_content: None,
            justify_items: None,
            justify_self: None,
            line_height_px: None,
        }
    }

    fn inherit_from(parent: &ComputedStyle, el: &Element) -> Self {
        Self {
            display: default_display(&el.name),
            position: Position::Static,
            color: parent.color,
            stroke: parent.stroke,
            fill: parent.fill,
            stroke_width: parent.stroke_width,
            stroke_dasharray: parent.stroke_dasharray.clone(),
            stroke_dashoffset: parent.stroke_dashoffset,
            r: None,
            box_shadows: Vec::new(),
            text_shadows: parent.text_shadows.clone(),
            drop_shadow: None,
            background: None,
            background_gradient: None,
            background_clip_text: false,
            background_image_url: None,
            background_size: BackgroundSize::Auto,
            background_repeat: BackgroundRepeat::Repeat,
            background_position: (Length::Px(0.0), Length::Px(0.0)),
            background_layers: Vec::new(),
            custom: parent.custom.clone(),
            font_size: parent.font_size,
            letter_spacing: parent.letter_spacing,
            bold: parent.bold,
            italic: parent.italic,
            mono: parent.mono,
            font_family: parent.font_family.clone(),
            underline: parent.underline,
            strike: parent.strike,
            visibility_hidden: parent.visibility_hidden,
            pointer_events: parent.pointer_events,
            break_word: parent.break_word,
            break_all: parent.break_all,
            aspect_ratio: None,
            center_blocks: parent.center_blocks || el.name == "center",
            float: Float::None,
            clear: Clear::None,
            top: None,
            right: None,
            bottom: None,
            left: None,
            list_style_type: parent.list_style_type,
            list_style_image: parent.list_style_image.clone(),
            cursor: parent.cursor,
            text_align: parent.text_align,
            text_transform: parent.text_transform,
            margin_top: 0.0,
            margin_right: 0.0,
            margin_bottom: 0.0,
            margin_left: 0.0,
            margin_left_auto: false,
            margin_right_auto: false,
            padding_top: 0.0,
            padding_right: 0.0,
            padding_bottom: 0.0,
            padding_left: 0.0,
            border_width: 0.0,
            border_color: Color::BLACK,
            border_top_width: 0.0,
            border_right_width: 0.0,
            border_bottom_width: 0.0,
            border_left_width: 0.0,
            border_top_color: Color::BLACK,
            border_right_color: Color::BLACK,
            border_bottom_color: Color::BLACK,
            border_left_color: Color::BLACK,
            border_top_style: BorderStyle::None,
            border_right_style: BorderStyle::None,
            border_bottom_style: BorderStyle::None,
            border_left_style: BorderStyle::None,
            border_top_width_specified: None,
            border_right_width_specified: None,
            border_bottom_width_specified: None,
            border_left_width_specified: None,
            border_top_style_set: false,
            border_right_style_set: false,
            border_bottom_style_set: false,
            border_left_style_set: false,
            outline: Outline::default(),
            border_radius: None,
            width: None,
            width_keyword: None,
            height: None,
            min_width: None,
            min_width_keyword: None,
            max_width: None,
            max_width_keyword: None,
            min_height: None,
            max_height: None,
            box_sizing_border: false,
            overflow_x: Overflow::Visible,
            overflow_y: Overflow::Visible,
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Start,
            align_items: AlignItems::Stretch,
            align_self: None,
            row_gap: 0.0,
            column_gap: 0.0,
            grid_template_columns: GridTemplate::None,
            grid_template_rows: GridTemplate::None,
            grid_column_start: GridLine::Auto,
            grid_column_end: GridLine::Auto,
            grid_row_start: GridLine::Auto,
            grid_row_end: GridLine::Auto,
            grid_template_areas: Vec::new(),
            opacity: 1.0,
            transform: Transform2D::default(),
            transform_ops: Vec::new(),
            z_index: None,
            animations: Vec::new(),
            anim_names: Vec::new(),
            anim_durations: Vec::new(),
            anim_delays: Vec::new(),
            anim_iterations: Vec::new(),
            anim_directions: Vec::new(),
            anim_fills: Vec::new(),
            anim_timings: Vec::new(),
            bg_lists: None,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: None,
            flex_wrap: FlexWrap::NoWrap,
            line_height_mult: parent.line_height_mult,
            preserve_whitespace: parent.preserve_whitespace,
            nowrap: parent.nowrap,
            vertical_align: parent.vertical_align,
            border_collapse: parent.border_collapse,
            border_spacing: None,
            content: None,
            object_fit: ObjectFit::Fill,
            object_position: (Length::Percent(50.0), Length::Percent(50.0)),
            transform_origin: (Length::Percent(50.0), Length::Percent(50.0)),
            filter_functions: Vec::new(),
            transitions: Vec::new(),
            transition_properties: vec!["all".to_string()],
            transition_durations: vec![0.0],
            transition_delays: vec![0.0],
            transition_timings: vec![TimingFunction::Ease],
            text_overflow: TextOverflow::Clip,
            user_select: parent.user_select,
            appearance: Appearance::Auto,
            touch_action: TouchAction::Auto,
            will_change: Vec::new(),
            text_wrap: parent.text_wrap,
            font_variant: parent.font_variant.clone(),
            counter_reset: Vec::new(),
            counter_increment: Vec::new(),
            counter_set: Vec::new(),
            text_size_adjust: parent.text_size_adjust,
            line_clamp: None,
            align_content: None,
            justify_items: None,
            justify_self: None,
            line_height_px: if parent.line_height_px.is_some() {
                parent.line_height_px
            } else {
                None
            },
        }
    }
}

impl ComputedStyle {
    pub fn side_width(&self, side: BorderSide) -> f32 {
        match side {
            BorderSide::Top => self.border_top_width,
            BorderSide::Right => self.border_right_width,
            BorderSide::Bottom => self.border_bottom_width,
            BorderSide::Left => self.border_left_width,
        }
    }

    pub fn side_color(&self, side: BorderSide) -> Color {
        match side {
            BorderSide::Top => self.border_top_color,
            BorderSide::Right => self.border_right_color,
            BorderSide::Bottom => self.border_bottom_color,
            BorderSide::Left => self.border_left_color,
        }
    }

    pub fn side_style(&self, side: BorderSide) -> BorderStyle {
        match side {
            BorderSide::Top => self.border_top_style,
            BorderSide::Right => self.border_right_style,
            BorderSide::Bottom => self.border_bottom_style,
            BorderSide::Left => self.border_left_style,
        }
    }

    fn side_width_specified(&self, side: BorderSide) -> Option<f32> {
        match side {
            BorderSide::Top => self.border_top_width_specified,
            BorderSide::Right => self.border_right_width_specified,
            BorderSide::Bottom => self.border_bottom_width_specified,
            BorderSide::Left => self.border_left_width_specified,
        }
    }

    fn side_style_was_set(&self, side: BorderSide) -> bool {
        match side {
            BorderSide::Top => self.border_top_style_set,
            BorderSide::Right => self.border_right_style_set,
            BorderSide::Bottom => self.border_bottom_style_set,
            BorderSide::Left => self.border_left_style_set,
        }
    }

    fn set_side_style_was_set(&mut self, side: BorderSide, value: bool) {
        match side {
            BorderSide::Top => self.border_top_style_set = value,
            BorderSide::Right => self.border_right_style_set = value,
            BorderSide::Bottom => self.border_bottom_style_set = value,
            BorderSide::Left => self.border_left_style_set = value,
        }
    }

    fn set_side_width_specified(&mut self, side: BorderSide, value: Option<f32>) {
        match side {
            BorderSide::Top => self.border_top_width_specified = value,
            BorderSide::Right => self.border_right_width_specified = value,
            BorderSide::Bottom => self.border_bottom_width_specified = value,
            BorderSide::Left => self.border_left_width_specified = value,
        }
    }

    fn set_side_effective_width(&mut self, side: BorderSide, width: f32) {
        match side {
            BorderSide::Top => self.border_top_width = width,
            BorderSide::Right => self.border_right_width = width,
            BorderSide::Bottom => self.border_bottom_width = width,
            BorderSide::Left => self.border_left_width = width,
        }
    }

    fn set_side_style_raw(&mut self, side: BorderSide, style: BorderStyle) {
        match side {
            BorderSide::Top => self.border_top_style = style,
            BorderSide::Right => self.border_right_style = style,
            BorderSide::Bottom => self.border_bottom_style = style,
            BorderSide::Left => self.border_left_style = style,
        }
    }

    fn set_side_color_value(&mut self, side: BorderSide, color: Color) {
        match side {
            BorderSide::Top => self.border_top_color = color,
            BorderSide::Right => self.border_right_color = color,
            BorderSide::Bottom => self.border_bottom_color = color,
            BorderSide::Left => self.border_left_color = color,
        }
    }

    /// Longhand `border-*-width`: directly sets the specified width.
    pub fn set_border_side_width(&mut self, side: BorderSide, width: f32) {
        let width = width.max(0.0);
        self.set_side_width_specified(side, Some(width));
        let effective = if self.side_style_was_set(side) && self.side_style(side).is_none() {
            0.0
        } else {
            width
        };
        self.set_side_effective_width(side, effective);
        self.sync_border_aggregate();
    }

    /// Longhand `border-*-style`.
    pub fn set_border_side_style(&mut self, side: BorderSide, style: BorderStyle) {
        self.set_side_style_raw(side, style);
        self.set_side_style_was_set(side, true);
        let effective = if style.is_none() {
            0.0
        } else {
            self.side_width_specified(side).unwrap_or(3.0)
        };
        self.set_side_effective_width(side, effective);
        self.sync_border_aggregate();
    }

    /// Longhand `border-*-color`.
    pub fn set_border_side_color(&mut self, side: BorderSide, color: Color) {
        self.set_side_color_value(side, color);
        self.sync_border_aggregate();
    }

    /// Apply a shorthand (`border`, `border-top`, ...) to selected sides.
    pub fn set_border_side_shorthand(
        &mut self,
        side: BorderSide,
        style: Option<BorderStyle>,
        width: Option<f32>,
        color: Option<Color>,
        current_color: Color,
    ) {
        let style = style.unwrap_or(BorderStyle::None);
        let specified = match (width, style.is_none()) {
            (Some(w), _) => Some(w.max(0.0)),
            (None, false) => Some(3.0),
            (None, true) => None,
        };
        self.set_side_style_raw(side, style);
        self.set_side_style_was_set(side, true);
        self.set_side_width_specified(side, specified);
        let effective = if style.is_none() {
            0.0
        } else {
            specified.unwrap_or(3.0)
        };
        self.set_side_effective_width(side, effective);
        self.set_side_color_value(side, color.unwrap_or(current_color));
        self.sync_border_aggregate();
    }

    fn copy_border_side_all(&mut self, src: &ComputedStyle, side: BorderSide) {
        self.set_side_style_raw(side, src.side_style(side));
        self.set_side_style_was_set(side, src.side_style_was_set(side));
        self.set_side_width_specified(side, src.side_width_specified(side));
        self.set_side_effective_width(side, src.side_width(side));
        self.set_side_color_value(side, src.side_color(side));
    }

    fn refresh_effective_from_style(&mut self, side: BorderSide) {
        let style = self.side_style(side);
        let effective = if style.is_none() {
            0.0
        } else {
            self.side_width_specified(side).unwrap_or(3.0)
        };
        self.set_side_effective_width(side, effective);
    }

    pub fn border_horizontal(&self) -> f32 {
        self.border_left_width + self.border_right_width
    }

    pub fn border_vertical(&self) -> f32 {
        self.border_top_width + self.border_bottom_width
    }

    /// Recompute the legacy aggregate `border_width` (max of the four sides)
    /// and `border_color` (color of the widest side, tie order bottom, right,
    /// top, left; with all-zero widths that order picks the reported color too).
    pub fn sync_border_aggregate(&mut self) {
        let order = [
            BorderSide::Bottom,
            BorderSide::Right,
            BorderSide::Top,
            BorderSide::Left,
        ];
        let mut max_width = 0.0_f32;
        let mut chosen: Option<BorderSide> = None;
        for side in order {
            let w = self.side_width(side);
            if w > max_width + 0.0001 {
                max_width = w;
                chosen = Some(side);
            }
        }
        self.border_width = max_width;
        self.border_color = match chosen {
            Some(side) => self.side_color(side),
            // All widths are zero: report the last side color in mapping order
            // (default black when nothing was set).
            None => self.border_left_color,
        };
    }
}

fn default_display(tag: &str) -> Display {
    match tag {
        "table" => Display::Table,
        "thead" => Display::TableHeaderGroup,
        "tbody" => Display::TableRowGroup,
        "tfoot" => Display::TableFooterGroup,
        "tr" => Display::TableRow,
        "td" | "th" => Display::TableCell,
        "caption" => Display::TableCaption,
        "col" | "colgroup" => Display::None,
        "li" => Display::ListItem,
        "button" | "input" | "select" | "textarea" => Display::InlineBlock,
        "html" | "body" | "div" | "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul" | "ol"
        | "header" | "footer" | "nav" | "main" | "section" | "article" | "aside"
        | "form" | "blockquote" | "pre" | "hr" | "figure" | "figcaption" | "dl" | "dt"
        | "dd" | "center" | "dir" | "menu" | "address" | "fieldset" | "legend" | "details"
        | "summary" | "dialog" | "search" | "hgroup" => Display::Block,
        "head" | "title" | "style" | "script" | "meta" | "link" | "noscript" | "template"
        | "iframe" | "canvas" | "svg" | "audio" | "video" | "source" | "track" | "param"
        | "option" | "optgroup" | "datalist" => Display::None,
        _ => Display::Inline,
    }
}

fn ua_form_style(el: &Element) -> &'static [(&'static str, &'static str)] {
    const TEXT_INPUT: &[(&str, &str)] = &[
        ("display", "inline-block"),
        ("box-sizing", "border-box"),
        ("color", "#111111"),
        ("background-color", "#ffffff"),
        ("border", "1px solid #767676"),
        ("border-radius", "2px"),
        ("padding", "1px 4px"),
        ("vertical-align", "middle"),
        ("cursor", "text"),
    ];
    const CHECKABLE: &[(&str, &str)] = &[
        ("display", "inline-block"),
        ("box-sizing", "border-box"),
        ("color", "#111111"),
        ("background-color", "#ffffff"),
        ("border", "1px solid #767676"),
        ("border-radius", "2px"),
        ("width", "13px"),
        ("height", "13px"),
        ("padding", "0"),
        ("vertical-align", "middle"),
        ("cursor", "default"),
    ];
    const BUTTON: &[(&str, &str)] = &[
        ("display", "inline-block"),
        ("box-sizing", "border-box"),
        ("color", "#111111"),
        ("background-color", "#efefef"),
        ("border", "1px solid #767676"),
        ("border-radius", "3px"),
        ("padding", "2px 10px"),
        ("text-align", "center"),
        ("vertical-align", "middle"),
        ("cursor", "pointer"),
    ];
    const TEXTAREA: &[(&str, &str)] = &[
        ("display", "inline-block"),
        ("box-sizing", "border-box"),
        ("color", "#111111"),
        ("background-color", "#ffffff"),
        ("border", "1px solid #767676"),
        ("border-radius", "2px"),
        ("padding", "2px 4px"),
        ("vertical-align", "middle"),
        ("cursor", "text"),
        ("white-space", "pre-wrap"),
    ];
    const SELECT: &[(&str, &str)] = &[
        ("display", "inline-block"),
        ("box-sizing", "border-box"),
        ("color", "#111111"),
        ("background-color", "#ffffff"),
        ("border", "1px solid #767676"),
        ("border-radius", "2px"),
        ("padding", "1px 4px"),
        ("vertical-align", "middle"),
        ("cursor", "pointer"),
    ];
    const NONE: &[(&str, &str)] = &[("display", "none")];

    match el.name.as_str() {
        "input" => {
            let ty = el
                .attr("type")
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            match ty.as_str() {
                "hidden" => NONE,
                "checkbox" | "radio" => CHECKABLE,
                "submit" | "reset" | "button" => BUTTON,
                _ => TEXT_INPUT,
            }
        }
        "button" => BUTTON,
        "textarea" => TEXTAREA,
        "select" => SELECT,
        "option" | "optgroup" | "datalist" => NONE,
        _ => &[],
    }
}

fn ua_style(tag: &str) -> &'static [(&'static str, &'static str)] {
    match tag {
        "body" => &[("margin", "8px")],
        "h1" => &[("font-size", "2em"), ("font-weight", "bold"), ("margin", "0.67em 0")],
        "h2" => &[("font-size", "1.5em"), ("font-weight", "bold"), ("margin", "0.83em 0")],
        "h3" => &[("font-size", "1.17em"), ("font-weight", "bold"), ("margin", "1em 0")],
        "h4" => &[("font-weight", "bold"), ("margin", "1.33em 0")],
        "h5" => &[("font-size", "0.83em"), ("font-weight", "bold"), ("margin", "1.67em 0")],
        "h6" => &[("font-size", "0.67em"), ("font-weight", "bold"), ("margin", "2.33em 0")],
        "p" => &[("margin", "1em 0")],
        "ul" | "dir" | "menu" => &[
            ("padding-left", "32px"),
            ("margin", "1em 0"),
            ("list-style-type", "disc"),
        ],
        "ol" => &[
            ("padding-left", "32px"),
            ("margin", "1em 0"),
            ("list-style-type", "decimal"),
        ],
        "li" => &[("margin", "0.25em 0")],
        "blockquote" => &[("margin", "1em 40px")],
        "pre" => &[("font-family", "monospace"), ("white-space", "pre"), ("margin", "1em 0")],
        "code" | "kbd" | "samp" | "tt" => &[("font-family", "monospace")],
        "a" => &[("color", "#1a56db"), ("text-decoration", "underline")],
        "strong" | "b" => &[("font-weight", "bold")],
        "em" | "i" | "cite" | "var" | "dfn" => &[("font-style", "italic")],
        "small" => &[("font-size", "0.85em")],
        "big" => &[("font-size", "1.2em")],
        "u" | "ins" => &[("text-decoration", "underline")],
        "s" | "strike" | "del" => &[("text-decoration", "line-through")],
        "sub" | "sup" => &[("font-size", "0.75em")],
        "nobr" => &[("white-space", "nowrap")],
        "mark" => &[("background-color", "#ffff00"), ("color", "#000000")],
        "hr" => &[("margin", "0.6em 0")],
        "center" => &[("text-align", "center")],
        "table" => &[("text-align", "start")],
        "th" => &[("font-weight", "bold"), ("text-align", "center"), ("padding", "1px")],
        "td" => &[("padding", "1px")],
        "caption" => &[("text-align", "center")],
        "figcaption" => &[("font-size", "0.9em"), ("color", "#666666")],
        _ => &[],
    }
}

fn split_value_tokens(value: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start: Option<usize> = None;
    for (i, ch) in value.char_indices() {
        match ch {
            '(' => {
                depth += 1;
                start.get_or_insert(i);
            }
            ')' => {
                depth = (depth - 1).max(0);
            }
            c if c.is_whitespace() && depth == 0 => {
                if let Some(s) = start.take() {
                    out.push(&value[s..i]);
                }
            }
            _ => {
                start.get_or_insert(i);
            }
        }
    }
    if let Some(s) = start {
        out.push(&value[s..]);
    }
    out
}

fn split_value_tokens_quoted(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in value.chars() {
        if let Some(q) = quote {
            current.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if escaped {
            escaped = false;
            current.push(ch);
            continue;
        }
        match ch {
            '\\' => {
                escaped = true;
                current.push(ch);
            }
            '"' | '\'' => {
                quote = Some(ch);
                current.push(ch);
            }
            '(' | '[' => {
                depth += 1;
                current.push(ch);
            }
            ')' | ']' => {
                depth = (depth - 1).max(0);
                current.push(ch);
            }
            c if c.is_whitespace() && depth == 0 => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn cursor_keyword(token: &str) -> Option<CursorKind> {
    match token.trim().to_ascii_lowercase().as_str() {
        "auto" => Some(CursorKind::Auto),
        "default" => Some(CursorKind::Default),
        "pointer" => Some(CursorKind::Pointer),
        "text" => Some(CursorKind::Text),
        "move" => Some(CursorKind::Move),
        "grab" => Some(CursorKind::Grab),
        "grabbing" => Some(CursorKind::Grabbing),
        "not-allowed" => Some(CursorKind::NotAllowed),
        "wait" => Some(CursorKind::Wait),
        "help" => Some(CursorKind::Help),
        _ => None,
    }
}

/// Parse a CSS `cursor` value. Comma-separated `url(...)` fallbacks are
/// skipped and the first supported keyword wins; unsupported values return
/// `None` so the declaration is ignored.
fn parse_cursor_kind(value: &str) -> Option<CursorKind> {
    let mut segments: Vec<&str> = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut start = 0usize;
    for (i, ch) in value.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            ',' if depth == 0 => {
                segments.push(&value[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    segments.push(&value[start..]);
    for segment in segments {
        for token in split_value_tokens(segment) {
            if let Some(kind) = cursor_keyword(token) {
                return Some(kind);
            }
        }
    }
    None
}

#[derive(Clone, Copy)]
enum WideMode {
    Inherit,
    Initial,
    Unset,
}

fn is_inherited_property(prop: &str) -> bool {
    matches!(
        prop,
        "color"
            | "stroke"
            | "fill"
            | "stroke-width"
            | "stroke-dasharray"
            | "stroke-dashoffset"
            | "text-shadow"
            | "font"
            | "font-family"
            | "font-size"
            | "letter-spacing"
            | "font-weight"
            | "font-style"
            | "line-height"
            | "text-align"
            | "text-transform"
            | "text-decoration"
            | "text-decoration-line"
            | "white-space"
            | "visibility"
            | "pointer-events"
            | "list-style"
            | "list-style-type"
            | "list-style-image"
            | "word-break"
            | "overflow-wrap"
            | "word-wrap"
            | "cursor"
            | "border-collapse"
            | "user-select"
            | "-webkit-user-select"
            | "-moz-user-select"
            | "-ms-user-select"
            | "text-wrap"
            | "font-variant"
            | "font-variant-caps"
            | "text-size-adjust"
            | "-webkit-text-size-adjust"
    )
}

fn parse_flex_factor_token(token: &str) -> Option<f32> {
    let n = parse_number(token)?;
    if n.is_finite() && n >= 0.0 {
        Some(n)
    } else {
        None
    }
}

/// Parse a single `flex-basis` token. Outer `Some` means valid syntax; the
/// inner value is `None` for the `auto`/content-sizing keywords (which share
/// the `ComputedStyle::flex_basis == None` representation).
fn parse_flex_basis_token(token: &str) -> Option<Option<Length>> {
    let t = token.trim();
    let tl = t.to_ascii_lowercase();
    match tl.as_str() {
        "auto" | "content" | "min-content" | "max-content" | "fit-content" => Some(None),
        _ => parse_length(t).map(Some),
    }
}

/// Parse the `flex` shorthand into `(grow, shrink, basis)`.
///
/// Grammar: `none | auto | initial | <grow> <shrink>? || <basis>` (with the
/// CSS rule that a unitless zero after two flex factors is a basis).
/// Returns `None` when the value is invalid so callers can roll back.
fn parse_flex_shorthand(value: &str) -> Option<(f32, f32, Option<Length>)> {
    let value_lc = value.trim().to_ascii_lowercase();
    match value_lc.as_str() {
        "none" => return Some((0.0, 0.0, None)),
        "auto" => return Some((1.0, 1.0, None)),
        "initial" => return Some((0.0, 1.0, None)),
        _ => {}
    }
    let tokens = split_value_tokens(value);
    if tokens.is_empty() || tokens.len() > 3 {
        return None;
    }
    let mut factors: Vec<f32> = Vec::new();
    let mut basis: Option<Option<Length>> = None;
    for token in &tokens {
        if let Some(f) = parse_flex_factor_token(token) {
            if factors.len() < 2 {
                factors.push(f);
                continue;
            }
            // A unitless zero after two flex factors is a flex-basis `0`
            // (e.g. `flex: 1 1 0`), per the Flexbox grammar note.
            if f == 0.0 && basis.is_none() {
                if let Some(b) = parse_flex_basis_token(token) {
                    basis = Some(b);
                    continue;
                }
            }
            return None;
        }
        if let Some(b) = parse_flex_basis_token(token) {
            if basis.is_some() {
                return None;
            }
            basis = Some(b);
            continue;
        }
        return None;
    }
    let grow = factors.first().copied().unwrap_or(1.0);
    let shrink = factors.get(1).copied().unwrap_or(1.0);
    let basis = match basis {
        Some(Some(len)) => Some(len),
        Some(None) => None,
        None => Some(Length::Percent(0.0)),
    };
    Some((grow, shrink, basis))
}

fn parse_flex_direction_value(value: &str) -> Option<FlexDirection> {
    match value.trim().to_ascii_lowercase().as_str() {
        "row" => Some(FlexDirection::Row),
        "row-reverse" => Some(FlexDirection::RowReverse),
        "column" => Some(FlexDirection::Column),
        "column-reverse" => Some(FlexDirection::ColumnReverse),
        _ => None,
    }
}

fn parse_flex_wrap_value(value: &str) -> Option<FlexWrap> {
    match value.trim().to_ascii_lowercase().as_str() {
        "nowrap" => Some(FlexWrap::NoWrap),
        "wrap" => Some(FlexWrap::Wrap),
        "wrap-reverse" => Some(FlexWrap::WrapReverse),
        _ => None,
    }
}

/// Parse the `flex-flow` shorthand: `<flex-direction> || <flex-wrap>`.
/// Returns `None` for invalid values so callers can leave prior state intact.
fn parse_flex_flow(value: &str) -> Option<(FlexDirection, FlexWrap)> {
    let tokens = split_value_tokens(value);
    if tokens.is_empty() || tokens.len() > 2 {
        return None;
    }
    let mut direction: Option<FlexDirection> = None;
    let mut wrap: Option<FlexWrap> = None;
    for token in tokens {
        if let Some(d) = parse_flex_direction_value(token) {
            if direction.is_some() {
                return None;
            }
            direction = Some(d);
        } else if let Some(w) = parse_flex_wrap_value(token) {
            if wrap.is_some() {
                return None;
            }
            wrap = Some(w);
        } else {
            return None;
        }
    }
    Some((
        direction.unwrap_or(FlexDirection::Row),
        wrap.unwrap_or(FlexWrap::NoWrap),
    ))
}

enum ParsedGridRepeat {
    Count(usize, Vec<GridTrack>),
    AutoFill(GridTrack),
    AutoFit(GridTrack),
}

fn parse_grid_track_depth(
    token: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
    depth: usize,
) -> Option<GridTrack> {
    if depth > 8 {
        return None;
    }
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    if lower == "auto" {
        return Some(GridTrack::Auto);
    }
    if let Some(inner) = strip_balanced_fn(t, "minmax") {
        let args = split_args(inner);
        if args.len() != 2 {
            return None;
        }
        let min = parse_grid_track_depth(args[0].trim(), style, ctx, depth + 1)?;
        if matches!(min, GridTrack::Fr(_)) {
            return None;
        }
        let max = parse_grid_track_depth(args[1].trim(), style, ctx, depth + 1)?;
        return Some(GridTrack::MinMax(Box::new(min), Box::new(max)));
    }
    if lower.starts_with("minmax(") || lower.starts_with("repeat(") {
        return None;
    }
    if let Some(num) = lower.strip_suffix("fr") {
        let v = parse_number(num)?;
        if !v.is_finite() || v < 0.0 {
            return None;
        }
        return Some(GridTrack::Fr(v));
    }
    if matches!(lower.as_str(), "none" | "auto-fill" | "auto-fit") {
        return None;
    }
    let len = parse_length(t)?;
    match len {
        Length::Percent(v) => {
            if !v.is_finite() || v < 0.0 {
                return None;
            }
            Some(GridTrack::Percent(v))
        }
        other => {
            let px = ctx.len(&other, style, ctx.vp.width);
            if !px.is_finite() || px < 0.0 {
                return None;
            }
            Some(GridTrack::Px(px))
        }
    }
}

fn parse_grid_track_list(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<Vec<GridTrack>> {
    let tokens = split_value_tokens(value);
    if tokens.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(tokens.len());
    for token in tokens {
        out.push(parse_grid_track_depth(token, style, ctx, 0)?);
    }
    Some(out)
}

fn parse_grid_repeat(
    inner: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<ParsedGridRepeat> {
    let args = split_args(inner);
    if args.len() != 2 {
        return None;
    }
    let count_part = args[0].trim();
    let track_part = args[1].trim();
    if count_part.is_empty() || track_part.is_empty() {
        return None;
    }
    let count_lower = count_part.to_ascii_lowercase();
    if count_lower == "auto-fill" || count_lower == "auto-fit" {
        // Auto repeats take a single fixed track.
        let tokens = split_value_tokens(track_part);
        if tokens.len() != 1 {
            return None;
        }
        let track = parse_grid_track_depth(tokens[0], style, ctx, 0)?;
        return Some(if count_lower == "auto-fill" {
            ParsedGridRepeat::AutoFill(track)
        } else {
            ParsedGridRepeat::AutoFit(track)
        });
    }
    let count: usize = count_part.parse().ok()?;
    if count == 0 {
        return None;
    }
    let tracks = parse_grid_track_list(track_part, style, ctx)?;
    if tracks.is_empty() {
        return None;
    }
    Some(ParsedGridRepeat::Count(count, tracks))
}

fn parse_grid_template_value(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<GridTemplate> {
    let v = value.trim();
    if v.is_empty() {
        return None;
    }
    if v.eq_ignore_ascii_case("none") {
        return Some(GridTemplate::None);
    }
    let tokens = split_value_tokens(v);
    if tokens.is_empty() {
        return None;
    }
    if tokens.len() == 1 {
        if let Some(inner) = strip_balanced_fn(tokens[0], "repeat") {
            return match parse_grid_repeat(inner, style, ctx)? {
                ParsedGridRepeat::Count(n, tracks) => Some(GridTemplate::Repeat(n, tracks)),
                ParsedGridRepeat::AutoFill(track) => Some(GridTemplate::RepeatAutoFill(track)),
                ParsedGridRepeat::AutoFit(track) => Some(GridTemplate::RepeatAutoFit(track)),
            };
        }
    }
    let mut tracks: Vec<GridTrack> = Vec::new();
    for token in &tokens {
        if let Some(inner) = strip_balanced_fn(token, "repeat") {
            match parse_grid_repeat(inner, style, ctx)? {
                ParsedGridRepeat::Count(n, repeated) => {
                    let total = n.checked_mul(repeated.len())?;
                    if total > 4096 || tracks.len().saturating_add(total) > 4096 {
                        return None;
                    }
                    for _ in 0..n {
                        tracks.extend(repeated.iter().cloned());
                    }
                }
                // Auto repeats cannot be mixed with explicit track lists.
                ParsedGridRepeat::AutoFill(_) | ParsedGridRepeat::AutoFit(_) => return None,
            }
        } else {
            tracks.push(parse_grid_track_depth(token, style, ctx, 0)?);
        }
    }
    if tracks.is_empty() {
        None
    } else {
        Some(GridTemplate::Tracks(tracks))
    }
}

fn grid_template_value_is_valid(value: &str) -> bool {
    let style = ComputedStyle::initial();
    let parent = ComputedStyle::initial();
    let ctx = ResolveCtx {
        parent: &parent,
        root_font_size: 16.0,
        vp: Viewport {
            width: 1280.0,
            height: 800.0,
        },
        el: None,
    };
    parse_grid_template_value(value, &style, &ctx).is_some()
}

/// Defensive caps for authored grid placement values. Oversized counts are
/// treated as invalid (the declaration falls back to the initial `auto`),
/// preventing giant implicit grids or area matrices.
pub const MAX_GRID_LINE: i32 = 1024;
pub const MAX_GRID_SPAN: usize = 128;
pub const MAX_GRID_AREA_ROWS: usize = 64;
pub const MAX_GRID_AREA_COLS: usize = 64;

fn parse_grid_line(value: &str) -> Option<GridLine> {
    let tokens = split_value_tokens(value.trim());
    match tokens.len() {
        1 => {
            let t = tokens[0].trim();
            if t.is_empty() {
                return None;
            }
            let lower = t.to_ascii_lowercase();
            if lower == "auto" {
                return Some(GridLine::Auto);
            }
            if let Ok(n) = t.parse::<i32>() {
                if n != 0 && n.abs() <= MAX_GRID_LINE {
                    return Some(GridLine::Line(n));
                }
                return None;
            }
            if matches!(
                lower.as_str(),
                "span" | "none" | "inherit" | "initial" | "unset" | "revert"
                    | "revert-layer"
            ) {
                return None;
            }
            if valid_css_ident_token(t) && t.len() <= 128 {
                Some(GridLine::Name(t.to_string()))
            } else {
                None
            }
        }
        2 if tokens[0].trim().eq_ignore_ascii_case("span") => {
            let n = tokens[1].trim().parse::<usize>().ok()?;
            if (1..=MAX_GRID_SPAN).contains(&n) {
                Some(GridLine::Span(n))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Split a slash-separated grid shorthand into 1..=4 trimmed non-empty parts.
fn split_grid_slash(value: &str, max_parts: usize) -> Option<Vec<&str>> {
    let parts: Vec<&str> = value.split('/').map(str::trim).collect();
    if parts.is_empty() || parts.len() > max_parts || parts.iter().any(|p| p.is_empty()) {
        return None;
    }
    Some(parts)
}

/// Parse `grid-column` / `grid-row`: `<grid-line> [ / <grid-line> ]`.
fn parse_grid_line_shorthand(value: &str) -> Option<(GridLine, GridLine)> {
    let parts = split_grid_slash(value, 2)?;
    let start = parse_grid_line(parts[0])?;
    let end = if let Some(p) = parts.get(1) {
        parse_grid_line(p)?
    } else if matches!(start, GridLine::Name(_)) {
        start.clone()
    } else {
        GridLine::Auto
    };
    Some((start, end))
}

/// Parse `grid-area`: up to four slash-separated `<grid-line>` values in
/// row-start / column-start / row-end / column-end order.
fn parse_grid_area_shorthand(value: &str) -> Option<(GridLine, GridLine, GridLine, GridLine)> {
    let parts = split_grid_slash(value, 4)?;
    let mut lines = Vec::with_capacity(4);
    for part in &parts {
        lines.push(parse_grid_line(part)?);
    }
    let row_start = lines[0].clone();
    let col_start = if let Some(v) = lines.get(1) {
        v.clone()
    } else {
        row_start.clone()
    };
    let row_end = if let Some(v) = lines.get(2) {
        v.clone()
    } else if matches!(row_start, GridLine::Name(_)) {
        row_start.clone()
    } else {
        GridLine::Auto
    };
    let col_end = if let Some(v) = lines.get(3) {
        v.clone()
    } else if matches!(col_start, GridLine::Name(_)) {
        col_start.clone()
    } else {
        GridLine::Auto
    };
    Some((row_start, col_start, row_end, col_end))
}

/// Parse `grid-template-areas`: quoted row strings each containing
/// whitespace-separated area names or `"."` for empty cells.
fn parse_grid_template_areas(value: &str) -> Option<Vec<Vec<String>>> {
    let v = value.trim();
    if v.is_empty() {
        return None;
    }
    if v.eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let tokens = split_value_tokens_quoted(v);
    if tokens.is_empty() || tokens.len() > MAX_GRID_AREA_ROWS {
        return None;
    }
    let mut rows = Vec::with_capacity(tokens.len());
    for token in tokens {
        let t = token.trim();
        let inner = if t.len() >= 2 {
            let bytes = t.as_bytes();
            let first = bytes[0] as char;
            let last = bytes[bytes.len() - 1] as char;
            if (first == '"' || first == '\'') && first == last {
                &t[1..t.len() - 1]
            } else {
                t
            }
        } else {
            t
        };
        let mut cells = Vec::new();
        for cell in inner.split_whitespace() {
            if cell.len() > 128 {
                return None;
            }
            if cell != "." && !valid_css_ident_token(cell) {
                return None;
            }
            cells.push(cell.to_string());
        }
        if cells.is_empty() || cells.len() > MAX_GRID_AREA_COLS {
            return None;
        }
        rows.push(cells);
    }
    if rows.is_empty() {
        None
    } else {
        Some(rows)
    }
}

fn parse_opacity_value(value: &str) -> Option<f32> {
    let t = value.trim();
    if t.is_empty() {
        return None;
    }
    let v = if let Some(pct) = t.strip_suffix('%') {
        parse_number(pct)? / 100.0
    } else {
        parse_number(t)?
    };
    if !v.is_finite() {
        return None;
    }
    Some(v.clamp(0.0, 1.0))
}

/// Split a transform value into individual function calls, allowing both
/// whitespace-separated and adjacent functions (`translateX(1px)rotate(2deg)`).
fn split_transform_functions(value: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut rest = value.trim();
    while !rest.is_empty() {
        let mut name_end = None;
        for (i, ch) in rest.char_indices() {
            if ch == '(' {
                name_end = Some(i);
                break;
            }
            if ch.is_whitespace() || !(ch.is_ascii_alphanumeric() || ch == '-') {
                return None;
            }
        }
        let name_end = name_end?;
        if name_end == 0 {
            return None;
        }
        let mut depth = 0i32;
        let mut quote: Option<char> = None;
        let mut escaped = false;
        let mut end = None;
        for (i, ch) in rest[name_end..].char_indices() {
            let abs = name_end + i;
            if let Some(q) = quote {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                }
                continue;
            }
            if escaped {
                escaped = false;
                continue;
            }
            match ch {
                '\\' => escaped = true,
                '"' | '\'' => quote = Some(ch),
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(abs + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        let end = end?;
        out.push(&rest[..end]);
        rest = rest[end..].trim_start();
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn split_transform_args(inner: &str) -> Option<Vec<&str>> {
    let t = inner.trim();
    if t.is_empty() {
        return None;
    }
    if t.contains(',') {
        let parts = split_args(t);
        if parts.iter().any(|p| p.trim().is_empty()) {
            return None;
        }
        Some(parts.into_iter().map(|p| p.trim()).collect())
    } else {
        let parts = split_value_tokens(t);
        if parts.is_empty() {
            None
        } else {
            Some(parts)
        }
    }
}

fn parse_translate_component(token: &str) -> Option<(f32, f32)> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    if let Some(pct) = lower.strip_suffix('%') {
        let v = parse_number(pct)?;
        if !v.is_finite() {
            return None;
        }
        return Some((0.0, v));
    }
    if let Some(px) = lower.strip_suffix("px") {
        let v = parse_number(px)?;
        if !v.is_finite() {
            return None;
        }
        return Some((v, 0.0));
    }
    if parse_number(&lower) == Some(0.0) {
        return Some((0.0, 0.0));
    }
    None
}

fn parse_rotate_angle_deg(token: &str) -> Option<f32> {
    let lower = token.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    let v = if let Some(n) = lower.strip_suffix("deg") {
        parse_number(n)?
    } else if let Some(n) = lower.strip_suffix("turn") {
        parse_number(n)? * 360.0
    } else if let Some(n) = lower.strip_suffix("grad") {
        parse_number(n)? * 0.9
    } else if let Some(n) = lower.strip_suffix("rad") {
        parse_number(n)? * 180.0 / std::f32::consts::PI
    } else if parse_number(&lower) == Some(0.0) {
        0.0
    } else {
        return None;
    };
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
}

fn parse_scale_factor(token: &str) -> Option<f32> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    let v = if let Some(pct) = t.strip_suffix('%') {
        parse_number(pct)? / 100.0
    } else {
        parse_number(t)?
    };
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
}

fn parse_transform_value(value: &str) -> Option<Transform2D> {
    parse_transform_with_ops(value).map(|(legacy, _)| legacy)
}

/// Parse a CSS `transform`/`-webkit-transform` declaration into the legacy
/// additive summary plus the ordered function list used for exact 2D matrix
/// composition at layout/paint time.
fn parse_transform_with_ops(value: &str) -> Option<(Transform2D, Vec<TransformOp>)> {
    let v = value.trim();
    if v.is_empty() {
        return None;
    }
    if v.eq_ignore_ascii_case("none") {
        return Some((Transform2D::default(), Vec::new()));
    }
    let functions = split_transform_functions(v)?;
    let mut out = Transform2D::default();
    let mut ops: Vec<TransformOp> = Vec::with_capacity(functions.len());
    for token in functions {
        let open = token.find('(')?;
        let name = token[..open].trim();
        if name.is_empty() {
            return None;
        }
        let inner = strip_balanced_fn(token, name)?;
        let name_lower = name.to_ascii_lowercase();
        match name_lower.as_str() {
            "translate" => {
                let args = split_transform_args(inner)?;
                if args.is_empty() || args.len() > 2 {
                    return None;
                }
                let (xpx, xpct) = parse_translate_component(args[0])?;
                let (ypx, ypct) = if args.len() == 2 {
                    parse_translate_component(args[1])?
                } else {
                    (0.0, 0.0)
                };
                out.translate_x_px += xpx;
                out.translate_x_pct += xpct;
                out.translate_y_px += ypx;
                out.translate_y_pct += ypct;
                ops.push(TransformOp::Translate {
                    x_px: xpx,
                    y_px: ypx,
                    x_pct: xpct,
                    y_pct: ypct,
                });
            }
            "translatex" => {
                let args = split_transform_args(inner)?;
                if args.len() != 1 {
                    return None;
                }
                let (px, pct) = parse_translate_component(args[0])?;
                out.translate_x_px += px;
                out.translate_x_pct += pct;
                ops.push(TransformOp::Translate {
                    x_px: px,
                    y_px: 0.0,
                    x_pct: pct,
                    y_pct: 0.0,
                });
            }
            "translatey" => {
                let args = split_transform_args(inner)?;
                if args.len() != 1 {
                    return None;
                }
                let (px, pct) = parse_translate_component(args[0])?;
                out.translate_y_px += px;
                out.translate_y_pct += pct;
                ops.push(TransformOp::Translate {
                    x_px: 0.0,
                    y_px: px,
                    x_pct: 0.0,
                    y_pct: pct,
                });
            }
            "scale" => {
                let args = split_transform_args(inner)?;
                if args.is_empty() || args.len() > 2 {
                    return None;
                }
                let x = parse_scale_factor(args[0])?;
                let y = if args.len() == 2 {
                    parse_scale_factor(args[1])?
                } else {
                    x
                };
                // Legacy Transform2D carries a uniform scale; keep multiplying
                // by the X factor as before for existing animation/field tests.
                out.scale *= x;
                ops.push(TransformOp::Scale { x, y });
            }
            "scalex" => {
                let args = split_transform_args(inner)?;
                if args.len() != 1 {
                    return None;
                }
                let s = parse_scale_factor(args[0])?;
                out.scale *= s;
                ops.push(TransformOp::Scale { x: s, y: 1.0 });
            }
            "scaley" => {
                let args = split_transform_args(inner)?;
                if args.len() != 1 {
                    return None;
                }
                let s = parse_scale_factor(args[0])?;
                out.scale *= s;
                ops.push(TransformOp::Scale { x: 1.0, y: s });
            }
            "rotate" | "rotatez" => {
                let args = split_transform_args(inner)?;
                if args.len() != 1 {
                    return None;
                }
                let deg = parse_rotate_angle_deg(args[0])?;
                out.rotate_deg += deg;
                ops.push(TransformOp::Rotate { deg });
            }
            "skew" => {
                let args = split_transform_args(inner)?;
                if args.is_empty() || args.len() > 2 {
                    return None;
                }
                let x_deg = parse_rotate_angle_deg(args[0])?;
                let y_deg = if args.len() == 2 {
                    parse_rotate_angle_deg(args[1])?
                } else {
                    0.0
                };
                ops.push(TransformOp::Skew { x_deg, y_deg });
            }
            "skewx" => {
                let args = split_transform_args(inner)?;
                if args.len() != 1 {
                    return None;
                }
                let x_deg = parse_rotate_angle_deg(args[0])?;
                ops.push(TransformOp::Skew { x_deg, y_deg: 0.0 });
            }
            "skewy" => {
                let args = split_transform_args(inner)?;
                if args.len() != 1 {
                    return None;
                }
                let y_deg = parse_rotate_angle_deg(args[0])?;
                ops.push(TransformOp::Skew { x_deg: 0.0, y_deg });
            }
            "matrix" => {
                let args = split_transform_args(inner)?;
                if args.len() != 6 {
                    return None;
                }
                let mut vals = [0.0_f32; 6];
                for (slot, arg) in vals.iter_mut().zip(args.iter()) {
                    *slot = parse_number(arg.trim())?;
                    if !slot.is_finite() {
                        return None;
                    }
                }
                ops.push(TransformOp::Matrix {
                    a: vals[0],
                    b: vals[1],
                    c: vals[2],
                    d: vals[3],
                    e: vals[4],
                    f: vals[5],
                });
            }
            // Syntactically valid but unsupported 2D/3D transform functions are
            // ignored while preserving the supported functions around them.
            _ => {}
        }
    }
    Some((out, ops))
}
fn parse_animation_time_ms(token: &str) -> Option<f32> {
    let t = token.trim().to_ascii_lowercase();
    let (num, mult) = if let Some(n) = t.strip_suffix("ms") {
        (n, 1.0)
    } else if let Some(n) = t.strip_suffix('s') {
        (n, 1000.0)
    } else {
        return None;
    };
    let v = parse_number(num)?;
    if !v.is_finite() {
        return None;
    }
    Some(v * mult)
}

fn parse_animation_time_list(value: &str, allow_negative: bool) -> Option<Vec<f32>> {
    let mut out = Vec::new();
    for item in split_top_level_commas(value) {
        let t = item.trim();
        if t.is_empty() {
            return None;
        }
        let ms = parse_animation_time_ms(t)?;
        if !allow_negative && ms < 0.0 {
            return None;
        }
        out.push(ms);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_animation_name_token(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    if t.eq_ignore_ascii_case("none") {
        return Some("none".to_string());
    }
    let unquoted = if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"'))
            || (t.starts_with('\'') && t.ends_with('\'')))
    {
        t[1..t.len() - 1].trim()
    } else {
        t
    };
    if unquoted.eq_ignore_ascii_case("none") {
        return Some("none".to_string());
    }
    if valid_custom_ident(unquoted) {
        Some(unquoted.to_string())
    } else {
        None
    }
}

fn parse_animation_name_list(value: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for item in split_top_level_commas(value) {
        let t = item.trim();
        if t.is_empty() {
            return None;
        }
        out.push(parse_animation_name_token(t)?);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_animation_iteration_list(value: &str) -> Option<Vec<f32>> {
    let mut out = Vec::new();
    for item in split_top_level_commas(value) {
        let t = item.trim().to_ascii_lowercase();
        if t.is_empty() {
            return None;
        }
        if t == "infinite" {
            out.push(f32::INFINITY);
        } else {
            let v = parse_number(&t)?;
            if !v.is_finite() || v < 0.0 {
                return None;
            }
            out.push(v);
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_animation_direction_list(value: &str) -> Option<Vec<AnimationDirection>> {
    let mut out = Vec::new();
    for item in split_top_level_commas(value) {
        let t = item.trim().to_ascii_lowercase();
        if t.is_empty() {
            return None;
        }
        let d = match t.as_str() {
            "normal" => AnimationDirection::Normal,
            "reverse" => AnimationDirection::Reverse,
            "alternate" => AnimationDirection::Alternate,
            "alternate-reverse" => AnimationDirection::AlternateReverse,
            _ => return None,
        };
        out.push(d);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_animation_fill_list(value: &str) -> Option<Vec<AnimationFill>> {
    let mut out = Vec::new();
    for item in split_top_level_commas(value) {
        let t = item.trim().to_ascii_lowercase();
        if t.is_empty() {
            return None;
        }
        let f = match t.as_str() {
            "none" => AnimationFill::None,
            "forwards" => AnimationFill::Forwards,
            "backwards" => AnimationFill::Backwards,
            "both" => AnimationFill::Both,
            _ => return None,
        };
        out.push(f);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_timing_function_token(token: &str) -> Option<TimingFunction> {
    let t = token.trim().to_ascii_lowercase();
    match t.as_str() {
        "linear" => Some(TimingFunction::Linear),
        "ease" => Some(TimingFunction::Ease),
        "ease-in" => Some(TimingFunction::EaseIn),
        "ease-out" => Some(TimingFunction::EaseOut),
        "ease-in-out" => Some(TimingFunction::EaseInOut),
        "step-start" => Some(TimingFunction::StepStart),
        "step-end" => Some(TimingFunction::StepEnd),
        _ => {
            if let Some(inner) = strip_balanced_fn(&t, "cubic-bezier") {
                let args = split_args(inner);
                if args.len() != 4 {
                    return None;
                }
                let mut vals = [0.0_f32; 4];
                for (i, arg) in args.iter().enumerate() {
                    let v = parse_number(arg.trim())?;
                    if !v.is_finite() {
                        return None;
                    }
                    vals[i] = v;
                }
                if !(0.0..=1.0).contains(&vals[0]) || !(0.0..=1.0).contains(&vals[2]) {
                    return None;
                }
                Some(TimingFunction::CubicBezier(vals[0], vals[1], vals[2], vals[3]))
            } else if let Some(inner) = strip_balanced_fn(&t, "steps") {
                let args = split_args(inner);
                if args.is_empty() || args.len() > 2 {
                    return None;
                }
                let count: i32 = args[0].trim().parse().ok()?;
                if count < 1 {
                    return None;
                }
                let position = if args.len() == 2 {
                    args[1].trim()
                } else {
                    "end"
                };
                match position {
                    "start" | "jump-start" => Some(TimingFunction::StepStart),
                    "end" | "jump-end" => Some(TimingFunction::StepEnd),
                    _ => None,
                }
            } else {
                None
            }
        }
    }
}

fn parse_animation_timing_list(value: &str) -> Option<Vec<TimingFunction>> {
    let mut out = Vec::new();
    for item in split_top_level_commas(value) {
        let t = item.trim();
        if t.is_empty() {
            return None;
        }
        out.push(parse_timing_function_token(t)?);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_animation_shorthand(value: &str) -> Option<Vec<AnimationSpec>> {
    let raw = value.trim();
    if raw.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for item in split_top_level_commas(raw) {
        let item = item.trim();
        if item.is_empty() {
            return None;
        }
        let tokens = split_value_tokens(item);
        if tokens.is_empty() {
            return None;
        }
        let mut spec = AnimationSpec {
            name: "none".to_string(),
            duration_ms: 0.0,
            delay_ms: 0.0,
            iteration_count: 1.0,
            direction: AnimationDirection::Normal,
            fill_mode: AnimationFill::None,
            timing: TimingFunction::Ease,
        };
        let mut times: Vec<f32> = Vec::new();
        let mut name_seen = false;
        let mut timing_seen = false;
        let mut iter_seen = false;
        let mut dir_seen = false;
        let mut fill_seen = false;
        for token in tokens {
            let t = token.trim();
            if t.is_empty() {
                continue;
            }
            let lower = t.to_ascii_lowercase();
            if let Some(ms) = parse_animation_time_ms(t) {
                if times.len() >= 2 {
                    return None;
                }
                times.push(ms);
                continue;
            }
            if lower == "none" {
                if !name_seen {
                    spec.name = "none".to_string();
                    name_seen = true;
                } else if !fill_seen {
                    spec.fill_mode = AnimationFill::None;
                    fill_seen = true;
                } else {
                    return None;
                }
                continue;
            }
            if !timing_seen {
                if let Some(tf) = parse_timing_function_token(t) {
                    spec.timing = tf;
                    timing_seen = true;
                    continue;
                }
            }
            if !iter_seen {
                if lower == "infinite" {
                    spec.iteration_count = f32::INFINITY;
                    iter_seen = true;
                    continue;
                }
                if let Some(v) = parse_number(t) {
                    if v.is_finite() && v >= 0.0 {
                        spec.iteration_count = v;
                        iter_seen = true;
                        continue;
                    }
                }
            }
            if !dir_seen {
                let d = match lower.as_str() {
                    "normal" => Some(AnimationDirection::Normal),
                    "reverse" => Some(AnimationDirection::Reverse),
                    "alternate" => Some(AnimationDirection::Alternate),
                    "alternate-reverse" => Some(AnimationDirection::AlternateReverse),
                    _ => None,
                };
                if let Some(d) = d {
                    spec.direction = d;
                    dir_seen = true;
                    continue;
                }
            }
            if !fill_seen {
                let f = match lower.as_str() {
                    "forwards" => Some(AnimationFill::Forwards),
                    "backwards" => Some(AnimationFill::Backwards),
                    "both" => Some(AnimationFill::Both),
                    _ => None,
                };
                if let Some(f) = f {
                    spec.fill_mode = f;
                    fill_seen = true;
                    continue;
                }
            }
            if !name_seen {
                if let Some(name) = parse_animation_name_token(t) {
                    spec.name = name;
                    name_seen = true;
                    continue;
                }
            }
            return None;
        }
        if times.len() == 1 {
            spec.duration_ms = times[0];
        } else if times.len() == 2 {
            spec.duration_ms = times[0];
            spec.delay_ms = times[1];
        }
        if spec.duration_ms < 0.0 {
            return None;
        }
        out.push(spec);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn pick_cyclic<T: Clone>(list: &[T], fallback: T, index: usize) -> T {
    if list.is_empty() {
        fallback
    } else {
        list[index % list.len()].clone()
    }
}

fn rebuild_animations_from_longhands(style: &mut ComputedStyle) {
    let len = style
        .anim_names
        .len()
        .max(style.anim_durations.len())
        .max(style.anim_delays.len())
        .max(style.anim_iterations.len())
        .max(style.anim_directions.len())
        .max(style.anim_fills.len())
        .max(style.anim_timings.len());
    let mut out = Vec::with_capacity(len);
    for index in 0..len {
        let name = pick_cyclic(&style.anim_names, "none".to_string(), index);
        let duration_ms = pick_cyclic(&style.anim_durations, 0.0, index);
        let delay_ms = pick_cyclic(&style.anim_delays, 0.0, index);
        let iteration_count = pick_cyclic(&style.anim_iterations, 1.0, index);
        let direction = pick_cyclic(
            &style.anim_directions,
            AnimationDirection::Normal,
            index,
        );
        let fill_mode = pick_cyclic(&style.anim_fills, AnimationFill::None, index);
        let timing = pick_cyclic(&style.anim_timings, TimingFunction::Ease, index);
        out.push(AnimationSpec {
            name,
            duration_ms,
            delay_ms,
            iteration_count,
            direction,
            fill_mode,
            timing,
        });
    }
    style.animations = out;
}

fn set_animation_longhands_from_specs(style: &mut ComputedStyle, specs: &[AnimationSpec]) {
    style.anim_names = specs.iter().map(|s| s.name.clone()).collect();
    style.anim_durations = specs.iter().map(|s| s.duration_ms).collect();
    style.anim_delays = specs.iter().map(|s| s.delay_ms).collect();
    style.anim_iterations = specs.iter().map(|s| s.iteration_count).collect();
    style.anim_directions = specs.iter().map(|s| s.direction).collect();
    style.anim_fills = specs.iter().map(|s| s.fill_mode).collect();
    style.anim_timings = specs.iter().map(|s| s.timing).collect();
    style.animations = specs.to_vec();
}

fn copy_animation_longhands(style: &mut ComputedStyle, src: &ComputedStyle) {
    style.anim_names = src.anim_names.clone();
    style.anim_durations = src.anim_durations.clone();
    style.anim_delays = src.anim_delays.clone();
    style.anim_iterations = src.anim_iterations.clone();
    style.anim_directions = src.anim_directions.clone();
    style.anim_fills = src.anim_fills.clone();
    style.anim_timings = src.anim_timings.clone();
}

fn find_keyframes_rule<'a>(sheets: &'a [StyleSheet], name: &str) -> Option<&'a KeyframesRule> {
    let mut found = None;
    for sheet in sheets {
        for rule in &sheet.keyframes {
            if rule.name == name {
                found = Some(rule);
            }
        }
    }
    found
}

fn cubic_bezier_sample(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let sample = |a1: f32, a2: f32, t: f32| -> f32 {
        let mt = 1.0 - t;
        3.0 * mt * mt * t * a1 + 3.0 * mt * t * t * a2 + t * t * t
    };
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for _ in 0..40 {
        let mid = (lo + hi) * 0.5;
        if sample(x1, x2, mid) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    sample(y1, y2, (lo + hi) * 0.5)
}

pub fn timing_sample(timing: TimingFunction, x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    match timing {
        TimingFunction::Linear => x,
        TimingFunction::Ease => cubic_bezier_sample(0.25, 0.1, 0.25, 1.0, x),
        TimingFunction::EaseIn => cubic_bezier_sample(0.42, 0.0, 1.0, 1.0, x),
        TimingFunction::EaseOut => cubic_bezier_sample(0.0, 0.0, 0.58, 1.0, x),
        TimingFunction::EaseInOut => cubic_bezier_sample(0.42, 0.0, 0.58, 1.0, x),
        TimingFunction::StepStart => 1.0,
        TimingFunction::StepEnd => {
            if x >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
        TimingFunction::CubicBezier(x1, y1, x2, y2) => cubic_bezier_sample(x1, y1, x2, y2, x),
    }
}

fn direction_progress(progress: f32, direction: AnimationDirection, iteration: f32) -> f32 {
    let odd = (iteration.floor() % 2.0).abs() >= 1.0;
    let flip = match direction {
        AnimationDirection::Normal => false,
        AnimationDirection::Reverse => true,
        AnimationDirection::Alternate => odd,
        AnimationDirection::AlternateReverse => !odd,
    };
    if flip {
        1.0 - progress
    } else {
        progress
    }
}

fn final_iteration(count: f32) -> (f32, f32) {
    if !count.is_finite() || count <= 0.0 {
        return (0.0, 0.0);
    }
    let floor = count.floor();
    if (count - floor).abs() < 1e-6 {
        (((floor - 1.0).max(0.0)), 1.0)
    } else {
        (floor, count - floor)
    }
}

fn animation_effect_progress(spec: &AnimationSpec, time_ms: f32) -> Option<f32> {
    let local = time_ms - spec.delay_ms;
    let duration = spec.duration_ms.max(0.0);
    let count = spec.iteration_count;
    let infinite = !count.is_finite() || count == f32::INFINITY;
    let total = if infinite {
        f32::INFINITY
    } else {
        duration * count.max(0.0)
    };
    // Direction is applied to the iteration progress before keyframe
    // segmentation; the timing function is applied per keyframe segment by
    // the track samplers.
    let finish = |raw: f32, iteration: f32| -> f32 {
        direction_progress(raw, spec.direction, iteration)
    };
    if local < 0.0 {
        if matches!(spec.fill_mode, AnimationFill::Backwards | AnimationFill::Both) {
            return Some(finish(0.0, 0.0));
        }
        return None;
    }
    if duration <= 0.0 {
        return Some(finish(0.0, 0.0));
    }
    if !infinite && local >= total {
        match spec.fill_mode {
            AnimationFill::Forwards | AnimationFill::Both => {
                let (iteration, raw) = final_iteration(count);
                return Some(finish(raw, iteration));
            }
            _ => return None,
        }
    }
    let iter_pos = local / duration;
    let iteration = if iter_pos.is_finite() && iter_pos > 0.0 {
        iter_pos.floor()
    } else {
        0.0
    };
    let raw = if iter_pos.is_finite() {
        (iter_pos - iteration).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some(finish(raw, iteration))
}

/// Sort track points by offset, let later declarations at the same offset win,
/// and add implicit 0%/100% endpoints using the base value.
fn prepare_track_points<V: Copy>(mut pts: Vec<(f32, V)>, base: V) -> Vec<(f32, V)> {
    pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut dedup: Vec<(f32, V)> = Vec::with_capacity(pts.len() + 2);
    for (offset, value) in pts {
        if let Some(last) = dedup.last_mut() {
            if (last.0 - offset).abs() < 1e-6 {
                last.1 = value;
                continue;
            }
        }
        dedup.push((offset, value));
    }
    if dedup[0].0 > 1e-6 {
        dedup.insert(0, (0.0, base));
    }
    if dedup.last().unwrap().0 < 1.0 - 1e-6 {
        dedup.push((1.0, base));
    }
    dedup
}

/// Pick the surrounding keyframe segment for `p` and the segment-local
/// progress `lp = (p - a.offset) / (b.offset - a.offset)`.
fn select_segment<V: Copy>(pts: &[(f32, V)], p: f32) -> (V, V, f32) {
    let n = pts.len();
    if n <= 1 {
        return (pts[0].1, pts[0].1, 0.0);
    }
    if p <= pts[0].0 {
        return (pts[0].1, pts[1].1, 0.0);
    }
    if p >= pts[n - 1].0 {
        return (pts[n - 2].1, pts[n - 1].1, 1.0);
    }
    for pair in pts.windows(2) {
        if p <= pair[1].0 {
            let span = pair[1].0 - pair[0].0;
            let lp = if span <= 1e-9 {
                1.0
            } else {
                ((p - pair[0].0) / span).clamp(0.0, 1.0)
            };
            return (pair[0].1, pair[1].1, lp);
        }
    }
    (pts[n - 2].1, pts[n - 1].1, 1.0)
}

fn sample_f32_track(
    pts: Vec<(f32, f32)>,
    base: f32,
    progress: f32,
    timing: TimingFunction,
) -> Option<f32> {
    if pts.is_empty() {
        return None;
    }
    let pts = prepare_track_points(pts, base);
    let (a, b, lp) = select_segment(&pts, progress.clamp(0.0, 1.0));
    let k = timing_sample(timing, lp);
    Some(a + (b - a) * k)
}

fn sample_opacity_track(
    frames: &[Keyframe],
    base: f32,
    progress: f32,
    timing: TimingFunction,
) -> Option<f32> {
    let pts: Vec<(f32, f32)> = frames
        .iter()
        .filter_map(|f| f.props.opacity.map(|v| (f.offset, v)))
        .collect();
    let v = sample_f32_track(pts, base.clamp(0.0, 1.0), progress, timing)?;
    Some(v.clamp(0.0, 1.0))
}

fn sample_dashoffset_track(
    frames: &[Keyframe],
    base: f32,
    progress: f32,
    timing: TimingFunction,
) -> Option<f32> {
    let pts: Vec<(f32, f32)> = frames
        .iter()
        .filter_map(|f| f.props.stroke_dashoffset.map(|v| (f.offset, v)))
        .collect();
    sample_f32_track(pts, base, progress, timing)
}

fn sample_radius_track(
    frames: &[Keyframe],
    base: Option<f32>,
    progress: f32,
    timing: TimingFunction,
) -> Option<f32> {
    let pts: Vec<(f32, f32)> = frames
        .iter()
        .filter_map(|f| f.props.r.map(|v| (f.offset, v)))
        .collect();
    if pts.is_empty() {
        return None;
    }
    let v = sample_f32_track(pts, base.unwrap_or(0.0), progress, timing)?;
    Some(v.max(0.0))
}

fn lerp_f32(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

fn lerp_transform(a: Transform2D, b: Transform2D, k: f32) -> Transform2D {
    Transform2D {
        translate_x_px: lerp_f32(a.translate_x_px, b.translate_x_px, k),
        translate_y_px: lerp_f32(a.translate_y_px, b.translate_y_px, k),
        translate_x_pct: lerp_f32(a.translate_x_pct, b.translate_x_pct, k),
        translate_y_pct: lerp_f32(a.translate_y_pct, b.translate_y_pct, k),
        scale: lerp_f32(a.scale, b.scale, k),
        rotate_deg: lerp_f32(a.rotate_deg, b.rotate_deg, k),
    }
}

fn sample_transform_track(
    frames: &[Keyframe],
    base: Transform2D,
    progress: f32,
    timing: TimingFunction,
) -> Option<Transform2D> {
    let pts: Vec<(f32, Transform2D)> = frames
        .iter()
        .filter_map(|f| f.props.transform.map(|v| (f.offset, v)))
        .collect();
    if pts.is_empty() {
        return None;
    }
    let pts = prepare_track_points(pts, base);
    let (a, b, lp) = select_segment(&pts, progress.clamp(0.0, 1.0));
    let k = timing_sample(timing, lp);
    Some(lerp_transform(a, b, k))
}

fn background_position_percent_base(style: &ComputedStyle) -> (f32, f32) {
    let x = match style.background_position.0 {
        Length::Percent(p) => p,
        _ => 0.0,
    };
    let y = match style.background_position.1 {
        Length::Percent(p) => p,
        _ => 50.0,
    };
    (x, y)
}

fn sample_background_pos_track(
    frames: &[Keyframe],
    base: f32,
    progress: f32,
    timing: TimingFunction,
    x_axis: bool,
) -> Option<f32> {
    let pts: Vec<(f32, f32)> = frames
        .iter()
        .filter_map(|f| {
            let v = if x_axis {
                f.props.background_pos_x_pct
            } else {
                f.props.background_pos_y_pct
            };
            v.map(|v| (f.offset, v))
        })
        .collect();
    sample_f32_track(pts, base, progress, timing)
}

/// Sampled animated paint properties for an element at `time_ms` since page
/// load/animation start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimatedPaint {
    pub opacity: f32,
    pub transform: Transform2D,
    pub stroke_dashoffset: f32,
    pub r: Option<f32>,
    /// Animated `background-position` X percentage when a keyframe track
    /// declares it; `None` otherwise.
    pub background_pos_x_pct: Option<f32>,
    /// Animated `background-position` Y percentage when a keyframe track
    /// declares it; `None` otherwise.
    pub background_pos_y_pct: Option<f32>,
}

/// True when at least one CSS animation on `style` is still changing at
/// `time_ms` (running, or waiting on a delay). Finished animations with
/// `forwards`/`both` fill are static and do not require redraws.
pub fn animations_running_at(style: &ComputedStyle, sheets: &[StyleSheet], time_ms: f32) -> bool {
    for spec in &style.animations {
        if spec.name.is_empty() || spec.name.eq_ignore_ascii_case("none") {
            continue;
        }
        let Some(rule) = find_keyframes_rule(sheets, &spec.name) else {
            continue;
        };
        if rule.frames.is_empty() {
            continue;
        }
        let duration = spec.duration_ms.max(0.0);
        if duration <= 0.0 {
            continue;
        }
        let local = time_ms - spec.delay_ms;
        let count = spec.iteration_count;
        let infinite = !count.is_finite() || count == f32::INFINITY;
        let total = if infinite { f32::INFINITY } else { duration * count.max(0.0) };
        if local < 0.0 {
            return true;
        }
        if infinite || local < total {
            return true;
        }
    }
    false
}

/// Effective paint properties combining base `ComputedStyle` values with
/// active CSS animations/keyframes from `sheets`.
///
/// Each property is sampled independently from keyframes that declare it
/// (implicit 0%/100% endpoints use the computed base value); later animations
/// override earlier ones per property. Timing functions apply per keyframe
/// segment.
pub fn animated_paint_at(
    style: &ComputedStyle,
    sheets: &[StyleSheet],
    time_ms: f32,
) -> AnimatedPaint {
    let mut paint = AnimatedPaint {
        opacity: style.opacity.clamp(0.0, 1.0),
        transform: style.transform,
        stroke_dashoffset: style.stroke_dashoffset,
        r: style.r,
        background_pos_x_pct: None,
        background_pos_y_pct: None,
    };
    let (base_bg_x, base_bg_y) = background_position_percent_base(style);
    for spec in &style.animations {
        if spec.name.is_empty() || spec.name.eq_ignore_ascii_case("none") {
            continue;
        }
        let Some(rule) = find_keyframes_rule(sheets, &spec.name) else {
            continue;
        };
        if rule.frames.is_empty() {
            continue;
        }
        let Some(progress) = animation_effect_progress(spec, time_ms) else {
            continue;
        };
        if let Some(v) = sample_opacity_track(&rule.frames, style.opacity, progress, spec.timing)
        {
            paint.opacity = v;
        }
        if let Some(t) = sample_transform_track(&rule.frames, style.transform, progress, spec.timing)
        {
            paint.transform = t;
        }
        if let Some(d) =
            sample_dashoffset_track(&rule.frames, style.stroke_dashoffset, progress, spec.timing)
        {
            paint.stroke_dashoffset = d;
        }
        if let Some(r) = sample_radius_track(&rule.frames, style.r, progress, spec.timing) {
            paint.r = Some(r);
        }
        if let Some(x) = sample_background_pos_track(
            &rule.frames,
            base_bg_x,
            progress,
            spec.timing,
            true,
        ) {
            paint.background_pos_x_pct = Some(x);
        }
        if let Some(y) = sample_background_pos_track(
            &rule.frames,
            base_bg_y,
            progress,
            spec.timing,
            false,
        ) {
            paint.background_pos_y_pct = Some(y);
        }
    }
    paint.opacity = paint.opacity.clamp(0.0, 1.0);
    if let Some(r) = paint.r {
        paint.r = Some(r.max(0.0));
    }
    paint
}

/// Effective opacity and transform for an element at `time_ms` since page
/// load/animation start, combining base `ComputedStyle` values with active CSS
/// animations/keyframes from `sheets`.
pub fn animated_style_at(
    style: &ComputedStyle,
    sheets: &[StyleSheet],
    time_ms: f32,
) -> (f32, Transform2D) {
    let paint = animated_paint_at(style, sheets, time_ms);
    (paint.opacity, paint.transform)
}

fn apply_wide_keyword(style: &mut ComputedStyle, prop: &str, parent: &ComputedStyle, mode: WideMode) {
    let use_parent = match mode {
        WideMode::Inherit => true,
        WideMode::Initial => false,
        WideMode::Unset => is_inherited_property(prop),
    };
    let initial_holder = ComputedStyle::initial();
    let src = if use_parent { parent } else { &initial_holder };
    match prop {
        "color" => style.color = src.color,
        "stroke" => style.stroke = src.stroke,
        "fill" => style.fill = src.fill,
        "stroke-width" => style.stroke_width = src.stroke_width,
        "stroke-dasharray" => style.stroke_dasharray = src.stroke_dasharray.clone(),
        "stroke-dashoffset" => style.stroke_dashoffset = src.stroke_dashoffset,
        "r" => style.r = src.r,
        "box-shadow" => style.box_shadows = src.box_shadows.clone(),
        "text-shadow" => style.text_shadows = src.text_shadows.clone(),
        "filter" | "-webkit-filter" => {
            style.drop_shadow = src.drop_shadow;
            style.filter_functions = src.filter_functions.clone();
        }
        "font-size" => style.font_size = src.font_size,
        "letter-spacing" => style.letter_spacing = src.letter_spacing,
        "font-weight" => style.bold = src.bold,
        "font-style" => style.italic = src.italic,
        "font-family" => {
            style.font_family = src.font_family.clone();
            style.mono = src.mono;
        }
        "font" => {
            style.font_size = src.font_size;
            style.bold = src.bold;
            style.italic = src.italic;
            style.mono = src.mono;
            style.font_family = src.font_family.clone();
            style.line_height_mult = src.line_height_mult;
            style.line_height_px = src.line_height_px;
            style.font_variant = src.font_variant.clone();
        }
        "font-variant" => style.font_variant = src.font_variant.clone(),
        "line-height" => {
            style.line_height_mult = src.line_height_mult;
            style.line_height_px = src.line_height_px;
        }
        "text-align" => style.text_align = src.text_align,
        "text-transform" => style.text_transform = src.text_transform,
        "text-decoration" | "text-decoration-line" => {
            style.underline = src.underline;
            style.strike = src.strike;
        }
        "white-space" => {
            style.preserve_whitespace = src.preserve_whitespace;
            style.nowrap = src.nowrap;
        }
        "word-break" => {
            style.break_all = src.break_all;
            style.break_word = src.break_word;
        }
        "overflow-wrap" | "word-wrap" => style.break_word = src.break_word,
        "visibility" => style.visibility_hidden = src.visibility_hidden,
        "pointer-events" => style.pointer_events = src.pointer_events,
        "list-style" => {
            style.list_style_type = src.list_style_type;
            style.list_style_image = src.list_style_image.clone();
        }
        "list-style-type" => style.list_style_type = src.list_style_type,
        "list-style-image" => style.list_style_image = src.list_style_image.clone(),
        "cursor" => style.cursor = src.cursor,
        "border-collapse" => style.border_collapse = src.border_collapse,
        "display" => style.display = src.display,
        "position" => style.position = src.position,
        "float" => style.float = src.float,
        "clear" => style.clear = src.clear,
        "top" => style.top = src.top.clone(),
        "right" => style.right = src.right.clone(),
        "bottom" => style.bottom = src.bottom.clone(),
        "left" => style.left = src.left.clone(),
        "width" => {
            style.width = src.width.clone();
            style.width_keyword = src.width_keyword;
        }
        "height" => style.height = src.height.clone(),
        "min-width" => {
            style.min_width = src.min_width.clone();
            style.min_width_keyword = src.min_width_keyword;
        }
        "max-width" => {
            style.max_width = src.max_width.clone();
            style.max_width_keyword = src.max_width_keyword;
        }
        "min-height" => style.min_height = src.min_height.clone(),
        "max-height" => style.max_height = src.max_height.clone(),
        "aspect-ratio" => style.aspect_ratio = src.aspect_ratio,
        "box-sizing" => style.box_sizing_border = src.box_sizing_border,
        "overflow" => {
            style.overflow_x = src.overflow_x;
            style.overflow_y = src.overflow_y;
        }
        "overflow-x" => style.overflow_x = src.overflow_x,
        "overflow-y" => style.overflow_y = src.overflow_y,
        "vertical-align" => style.vertical_align = src.vertical_align,
        "background" => {
            style.background = src.background;
            style.background_gradient = src.background_gradient.clone();
            style.background_clip_text = src.background_clip_text;
            style.background_image_url = src.background_image_url.clone();
            style.background_size = src.background_size;
            style.background_repeat = src.background_repeat;
            style.background_position = src.background_position.clone();
            style.background_layers = src.background_layers.clone();
            style.bg_lists = src.bg_lists.clone();
        }
        "background-color" => style.background = src.background,
        "background-image" => {
            let images = src.bg_lists.as_ref().and_then(|l| l.images.clone());
            update_bg_lists(style, |lists| lists.images = images);
        }
        "background-size" => {
            let sizes = src.bg_lists.as_ref().and_then(|l| l.sizes.clone());
            update_bg_lists(style, |lists| lists.sizes = sizes);
        }
        "background-repeat" => {
            let repeats = src.bg_lists.as_ref().and_then(|l| l.repeats.clone());
            update_bg_lists(style, |lists| lists.repeats = repeats);
        }
        "background-position" => {
            let positions = src.bg_lists.as_ref().and_then(|l| l.positions.clone());
            update_bg_lists(style, |lists| lists.positions = positions);
        }
        "background-clip" | "-webkit-background-clip" => {
            style.background_clip_text = src.background_clip_text
        }
        "margin" => {
            style.margin_top = src.margin_top;
            style.margin_right = src.margin_right;
            style.margin_bottom = src.margin_bottom;
            style.margin_left = src.margin_left;
            style.margin_left_auto = src.margin_left_auto;
            style.margin_right_auto = src.margin_right_auto;
        }
        "margin-top" => style.margin_top = src.margin_top,
        "margin-right" => {
            style.margin_right = src.margin_right;
            style.margin_right_auto = src.margin_right_auto;
        }
        "margin-bottom" => style.margin_bottom = src.margin_bottom,
        "margin-left" | "margin-inline-start" | "margin-block-start" => {
            if prop == "margin-block-start" {
                style.margin_top = src.margin_top;
            } else {
                style.margin_left = src.margin_left;
                style.margin_left_auto = src.margin_left_auto;
            }
        }
        "margin-inline-end" | "margin-block-end" => {
            if prop == "margin-block-end" {
                style.margin_bottom = src.margin_bottom;
            } else {
                style.margin_right = src.margin_right;
                style.margin_right_auto = src.margin_right_auto;
            }
        }
        "margin-inline" => {
            style.margin_left = src.margin_left;
            style.margin_left_auto = src.margin_left_auto;
            style.margin_right = src.margin_right;
            style.margin_right_auto = src.margin_right_auto;
        }
        "margin-block" => {
            style.margin_top = src.margin_top;
            style.margin_bottom = src.margin_bottom;
        }
        "padding" => {
            style.padding_top = src.padding_top;
            style.padding_right = src.padding_right;
            style.padding_bottom = src.padding_bottom;
            style.padding_left = src.padding_left;
        }
        "padding-top" => style.padding_top = src.padding_top,
        "padding-right" => style.padding_right = src.padding_right,
        "padding-bottom" => style.padding_bottom = src.padding_bottom,
        "padding-left" | "padding-inline-start" => style.padding_left = src.padding_left,
        "padding-inline-end" => style.padding_right = src.padding_right,
        "padding-block-start" => style.padding_top = src.padding_top,
        "padding-block-end" => style.padding_bottom = src.padding_bottom,
        "padding-inline" => {
            style.padding_left = src.padding_left;
            style.padding_right = src.padding_right;
        }
        "padding-block" => {
            style.padding_top = src.padding_top;
            style.padding_bottom = src.padding_bottom;
        }
        "inset" | "inset-inline" | "inset-block" | "inset-inline-start"
        | "inset-inline-end" | "inset-block-start" | "inset-block-end" => {
            let copy = |style: &mut ComputedStyle, which: &str| match which {
                "top" => style.top = src.top.clone(),
                "right" => style.right = src.right.clone(),
                "bottom" => style.bottom = src.bottom.clone(),
                _ => style.left = src.left.clone(),
            };
            match prop {
                "inset" => {
                    copy(style, "top");
                    copy(style, "right");
                    copy(style, "bottom");
                    copy(style, "left");
                }
                "inset-inline" => {
                    copy(style, "left");
                    copy(style, "right");
                }
                "inset-block" => {
                    copy(style, "top");
                    copy(style, "bottom");
                }
                "inset-inline-start" => copy(style, "left"),
                "inset-inline-end" => copy(style, "right"),
                "inset-block-start" => copy(style, "top"),
                _ => copy(style, "bottom"),
            }
        }
        "outline" => {
            style.outline = Outline {offset: style.outline.offset, ..src.outline};
        }
        "outline-offset" => style.outline.offset = src.outline.offset,
        "outline-color" => style.outline.color = src.outline.color,
        "outline-style" => style.outline.style = src.outline.style,
        "outline-width" => style.outline.width = src.outline.width,
        "border" => {
            for side in BorderSide::all() {
                style.copy_border_side_all(src, side);
            }
            style.sync_border_aggregate();
        }
        "border-width" => {
            for side in BorderSide::all() {
                style.set_side_width_specified(side, src.side_width_specified(side));
                style.set_side_effective_width(side, src.side_width(side));
            }
            style.sync_border_aggregate();
        }
        "border-style" => {
            for side in BorderSide::all() {
                style.set_side_style_raw(side, src.side_style(side));
                style.set_side_style_was_set(side, true);
                style.refresh_effective_from_style(side);
            }
            style.sync_border_aggregate();
        }
        "border-color" => {
            for side in BorderSide::all() {
                style.set_side_color_value(side, src.side_color(side));
            }
            style.sync_border_aggregate();
        }
        "border-top" | "border-right" | "border-bottom" | "border-left"
        | "border-block" | "border-block-start" | "border-block-end"
        | "border-inline" | "border-inline-start" | "border-inline-end" => {
            for side in border_shorthand_sides(prop) {
                style.copy_border_side_all(src, *side);
            }
            style.sync_border_aggregate();
        }
        other if border_longhand_target(other).is_some() => {
            let (side, kind) = border_longhand_target(other).unwrap();
            match kind {
                "width" => {
                    style.set_side_width_specified(side, src.side_width_specified(side));
                    style.set_side_effective_width(side, src.side_width(side));
                }
                "style" => {
                    style.set_side_style_raw(side, src.side_style(side));
                    style.set_side_style_was_set(side, true);
                    style.refresh_effective_from_style(side);
                }
                _ => style.set_side_color_value(side, src.side_color(side)),
            }
            style.sync_border_aggregate();
        }
        "border-radius" => style.border_radius = src.border_radius.clone(),
        "border-spacing" => style.border_spacing = src.border_spacing,
        "flex" | "flex-grow" | "flex-shrink" | "flex-basis" => {
            if prop == "flex" || prop == "flex-grow" {
                style.flex_grow = src.flex_grow;
            }
            if prop == "flex" || prop == "flex-shrink" {
                style.flex_shrink = src.flex_shrink;
            }
            if prop == "flex" || prop == "flex-basis" {
                style.flex_basis = src.flex_basis.clone();
            }
        }
        "flex-direction" => style.flex_direction = src.flex_direction,
        "flex-wrap" => style.flex_wrap = src.flex_wrap,
        "flex-flow" => {
            style.flex_direction = src.flex_direction;
            style.flex_wrap = src.flex_wrap;
        }
        "justify-content" => style.justify_content = src.justify_content,
        "align-items" => style.align_items = src.align_items,
        "align-self" => style.align_self = src.align_self,
        "align-content" => style.align_content = src.align_content,
        "justify-items" => style.justify_items = src.justify_items,
        "justify-self" => style.justify_self = src.justify_self,
        "place-items" => {
            style.align_items = src.align_items;
            style.justify_items = src.justify_items;
        }
        "place-content" => {
            style.align_content = src.align_content;
            style.justify_content = src.justify_content;
        }
        "place-self" => {
            style.align_self = src.align_self;
            style.justify_self = src.justify_self;
        }
        "gap" | "row-gap" | "column-gap" => {
            if prop == "gap" || prop == "row-gap" {
                style.row_gap = src.row_gap;
            }
            if prop == "gap" || prop == "column-gap" {
                style.column_gap = src.column_gap;
            }
        }
        "grid-template-columns" => {
            style.grid_template_columns = src.grid_template_columns.clone();
        }
        "grid-template-rows" => {
            style.grid_template_rows = src.grid_template_rows.clone();
        }
        "grid-template-areas" => {
            style.grid_template_areas = src.grid_template_areas.clone();
        }
        "grid-column-start" => style.grid_column_start = src.grid_column_start.clone(),
        "grid-column-end" => style.grid_column_end = src.grid_column_end.clone(),
        "grid-row-start" => style.grid_row_start = src.grid_row_start.clone(),
        "grid-row-end" => style.grid_row_end = src.grid_row_end.clone(),
        "grid-column" => {
            style.grid_column_start = src.grid_column_start.clone();
            style.grid_column_end = src.grid_column_end.clone();
        }
        "grid-row" => {
            style.grid_row_start = src.grid_row_start.clone();
            style.grid_row_end = src.grid_row_end.clone();
        }
        "grid-area" => {
            style.grid_row_start = src.grid_row_start.clone();
            style.grid_column_start = src.grid_column_start.clone();
            style.grid_row_end = src.grid_row_end.clone();
            style.grid_column_end = src.grid_column_end.clone();
        }
        "opacity" => style.opacity = src.opacity,
        "transform" => style.transform = src.transform,
        "animation" => {
            copy_animation_longhands(style, src);
            rebuild_animations_from_longhands(style);
        }
        "animation-name" => {
            style.anim_names = src.anim_names.clone();
            rebuild_animations_from_longhands(style);
        }
        "animation-duration" => {
            style.anim_durations = src.anim_durations.clone();
            rebuild_animations_from_longhands(style);
        }
        "animation-delay" => {
            style.anim_delays = src.anim_delays.clone();
            rebuild_animations_from_longhands(style);
        }
        "animation-iteration-count" => {
            style.anim_iterations = src.anim_iterations.clone();
            rebuild_animations_from_longhands(style);
        }
        "animation-direction" => {
            style.anim_directions = src.anim_directions.clone();
            rebuild_animations_from_longhands(style);
        }
        "animation-fill-mode" => {
            style.anim_fills = src.anim_fills.clone();
            rebuild_animations_from_longhands(style);
        }
        "animation-timing-function" => {
            style.anim_timings = src.anim_timings.clone();
            rebuild_animations_from_longhands(style);
        }
        "content" => style.content = src.content.clone(),
        "object-fit" => style.object_fit = src.object_fit,
        "object-position" => style.object_position = src.object_position.clone(),
        "transform-origin" => style.transform_origin = src.transform_origin.clone(),
        "transition" | "-webkit-transition" | "transition-property"
        | "transition-duration" | "transition-delay" | "transition-timing-function"
        | "-webkit-transition-property" | "-webkit-transition-duration"
        | "-webkit-transition-delay" | "-webkit-transition-timing-function" => {
            let base = prop.strip_prefix("-webkit-").unwrap_or(prop);
            if base == "transition" {
                style.transition_properties = src.transition_properties.clone();
                style.transition_durations = src.transition_durations.clone();
                style.transition_delays = src.transition_delays.clone();
                style.transition_timings = src.transition_timings.clone();
                style.transitions = src.transitions.clone();
            } else {
                match base {
                    "transition-property" => {
                        style.transition_properties = src.transition_properties.clone()
                    }
                    "transition-duration" => {
                        style.transition_durations = src.transition_durations.clone()
                    }
                    "transition-delay" => style.transition_delays = src.transition_delays.clone(),
                    _ => style.transition_timings = src.transition_timings.clone(),
                }
                rebuild_transitions(style);
            }
        }
        "text-overflow" => style.text_overflow = src.text_overflow,
        "user-select" | "-webkit-user-select" | "-moz-user-select" | "-ms-user-select" => {
            style.user_select = src.user_select
        }
        "appearance" | "-webkit-appearance" | "-moz-appearance" => {
            style.appearance = src.appearance
        }
        "touch-action" => style.touch_action = src.touch_action,
        "will-change" => style.will_change = src.will_change.clone(),
        "text-wrap" => {
            style.text_wrap = src.text_wrap;
            style.nowrap = src.nowrap;
        }
        "counter-reset" => style.counter_reset = src.counter_reset.clone(),
        "counter-increment" => style.counter_increment = src.counter_increment.clone(),
        "counter-set" => style.counter_set = src.counter_set.clone(),
        "text-size-adjust" | "-webkit-text-size-adjust" => {
            style.text_size_adjust = src.text_size_adjust
        }
        "line-clamp" | "-webkit-line-clamp" => style.line_clamp = src.line_clamp,
        _ => {}
    }
}

fn resolve_color_value(token: &str, style: &ComputedStyle) -> Option<Color> {
    if token.trim().eq_ignore_ascii_case("currentcolor") {
        Some(style.color)
    } else {
        parse_color(token)
    }
}

fn parse_font_size_value(value: &str, parent_size: f32, ctx: &ResolveCtx) -> Option<f32> {
    let value_lc = value.trim().to_ascii_lowercase();
    match value_lc.as_str() {
        "xx-small" => Some(9.0),
        "x-small" => Some(11.0),
        "small" => Some(13.0),
        "medium" => Some(16.0),
        "large" => Some(18.0),
        "x-large" => Some(24.0),
        "xx-large" => Some(32.0),
        "smaller" => Some(parent_size * 0.85),
        "larger" => Some(parent_size * 1.2),
        _ => parse_length(value).map(|len| match len {
            Length::Em(v) => v * parent_size,
            Length::Rem(v) => v * ctx.root_font_size,
            Length::Percent(v) => v / 100.0 * parent_size,
            other => resolve_length(&other, parent_size, ctx.root_font_size, parent_size, ctx.vp),
        }),
    }
}

/// Parse `letter-spacing`: `normal` -> 0, otherwise a non-percentage length
/// resolved against the element's own computed font size for `em`.
fn parse_letter_spacing_value(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<f32> {
    let t = value.trim();
    if t.is_empty() {
        return None;
    }
    if t.eq_ignore_ascii_case("normal") {
        return Some(0.0);
    }
    let len = parse_length(t)?;
    if css_length_has_percent(&len) {
        return None;
    }
    let px = ctx.len(&len, style, 0.0);
    if px.is_finite() {
        Some(px)
    } else {
        None
    }
}

fn apply_line_height_value(style: &mut ComputedStyle, value: &str, ctx: &ResolveCtx) {
    let v = value.trim().to_ascii_lowercase();
    if v.is_empty() {
        return;
    }
    if v == "normal" {
        style.line_height_mult = 1.5;
        style.line_height_px = None;
        return;
    }
    if let Some(pct) = v.strip_suffix('%').and_then(parse_number) {
        if pct.is_finite() && pct >= 0.0 {
            let px = (pct / 100.0 * style.font_size).max(0.0);
            if px.is_finite() {
                style.line_height_px = Some(px);
                style.line_height_mult = px / style.font_size.max(1.0);
            }
        }
        return;
    }
    if let Some(len) = parse_length(value) {
        let px = match &len {
            Length::Percent(p) => p / 100.0 * style.font_size,
            _ => resolve_length(&len, style.font_size, ctx.root_font_size, style.font_size, ctx.vp),
        };
        if px.is_finite() && px >= 0.0 {
            style.line_height_px = Some(px);
            style.line_height_mult = px / style.font_size.max(1.0);
        }
        return;
    }
    if let Some(x) = parse_number(&v) {
        if x.is_finite() && x >= 0.0 {
            style.line_height_mult = x;
            style.line_height_px = None;
        }
    }
}

fn apply_font_family_value(style: &mut ComputedStyle, value: &str) {
    style.mono = value.to_ascii_lowercase().contains("mono")
        || value.to_ascii_lowercase().contains("courier")
        || value.to_ascii_lowercase().contains("consolas")
        || value.to_ascii_lowercase().contains("menlo");
    let first_raw = split_top_level_commas(value)
        .first()
        .copied()
        .unwrap_or("")
        .trim();
    let first = first_raw
        .trim_matches(|c| c == '"' || c == '\'')
        .trim()
        .to_ascii_lowercase();
    let generic = matches!(
        first.as_str(),
        "" | "sans-serif"
            | "serif"
            | "monospace"
            | "system-ui"
            | "ui-monospace"
            | "ui-sans-serif"
            | "ui-serif"
            | "cursive"
            | "fantasy"
            | "inherit"
            | "initial"
            | "unset"
    );
    style.font_family = if generic { None } else { Some(first) };
}

struct ResolveCtx<'a> {
    parent: &'a ComputedStyle,
    root_font_size: f32,
    vp: Viewport,
    /// Element currently being styled (used by `content: attr(...)`).
    el: Option<&'a Element>,
}

impl ResolveCtx<'_> {
    fn len(&self, len: &Length, style: &ComputedStyle, percent_base: f32) -> f32 {
        resolve_length(len, style.font_size, self.root_font_size, percent_base, self.vp)
    }
}

fn replace_ci(haystack: &str, needle: &str, replacement: &str) -> String {
    let lower = haystack.to_ascii_lowercase();
    let needle_l = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(haystack.len());
    let mut rest = haystack;
    let mut lower_rest = lower.as_str();
    while let Some(idx) = lower_rest.find(&needle_l) {
        out.push_str(&rest[..idx]);
        out.push_str(replacement);
        rest = &rest[idx + needle_l.len()..];
        lower_rest = &lower_rest[idx + needle_l.len()..];
    }
    out.push_str(rest);
    out
}

fn expand_vars(input: &str, custom: &[(String, String)]) -> String {
    expand_vars_depth(input, custom, 0)
}

fn find_ci(haystack: &str, needle: &str) -> Option<usize> {
    haystack
        .to_ascii_lowercase()
        .find(&needle.to_ascii_lowercase())
}

fn contains_var_function(input: &str) -> bool {
    let mut rest = input;
    while let Some(idx) = find_ci(rest, "var(") {
        let boundary = idx == 0
            || rest[..idx]
                .chars()
                .next_back()
                .map(|c| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                .unwrap_or(true);
        if boundary {
            return true;
        }
        rest = &rest[idx + 4..];
    }
    false
}

fn expand_vars_depth(input: &str, custom: &[(String, String)], depth: usize) -> String {
    if depth > 12 {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(idx) = find_ci(rest, "var(") {
        let boundary = idx == 0
            || rest[..idx]
                .chars()
                .next_back()
                .map(|c| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                .unwrap_or(true);
        if !boundary {
            out.push_str(&rest[..idx + 4]);
            rest = &rest[idx + 4..];
            continue;
        }
        out.push_str(&rest[..idx]);
        let after = &rest[idx + 4..];
        let mut depth_p = 1i32;
        let mut quote: Option<char> = None;
        let mut escaped = false;
        let mut end = None;
        for (i, ch) in after.char_indices() {
            if let Some(q) = quote {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                }
                continue;
            }
            if escaped {
                escaped = false;
                continue;
            }
            match ch {
                '\\' => escaped = true,
                '"' | '\'' => quote = Some(ch),
                '(' => depth_p += 1,
                ')' => {
                    depth_p -= 1;
                    if depth_p == 0 {
                        end = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else {
            out.push_str(&rest[idx..]);
            return out;
        };
        let inner = &after[..end];
        let mut comma = None;
        let mut d = 0i32;
        let mut br = 0i32;
        let mut quote: Option<char> = None;
        let mut escaped = false;
        for (i, ch) in inner.char_indices() {
            if let Some(q) = quote {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                }
                continue;
            }
            if escaped {
                escaped = false;
                continue;
            }
            match ch {
                '\\' => escaped = true,
                '"' | '\'' => quote = Some(ch),
                '(' => d += 1,
                ')' => d -= 1,
                '[' => br += 1,
                ']' => br -= 1,
                ',' if d == 0 && br == 0 => {
                    comma = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let (name_part, fallback) = match comma {
            Some(c) => (&inner[..c], Some(&inner[c + 1..])),
            None => (inner, None),
        };
        let name = name_part.trim();
        let replacement = custom
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| expand_vars_depth(v, custom, depth + 1));
        match replacement {
            Some(v) => out.push_str(&v),
            None => {
                if let Some(fb) = fallback {
                    out.push_str(&expand_vars_depth(fb.trim(), custom, depth + 1));
                } else {
                    out.push_str(&rest[idx..idx + 4 + end + 1]);
                }
            }
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn contains_env_function(input: &str) -> bool {
    let mut rest = input;
    while let Some(idx) = find_ci(rest, "env(") {
        let boundary = idx == 0
            || rest[..idx]
                .chars()
                .next_back()
                .map(|c| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                .unwrap_or(true);
        if boundary {
            return true;
        }
        rest = &rest[idx + 4..];
    }
    false
}

fn expand_envs_depth(input: &str, depth: usize) -> String {
    if depth > 8 {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(idx) = find_ci(rest, "env(") {
        let boundary = idx == 0
            || rest[..idx]
                .chars()
                .next_back()
                .map(|c| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                .unwrap_or(true);
        if !boundary {
            out.push_str(&rest[..idx + 4]);
            rest = &rest[idx + 4..];
            continue;
        }
        out.push_str(&rest[..idx]);
        let after = &rest[idx + 4..];
        let mut depth_p = 1i32;
        let mut quote: Option<char> = None;
        let mut escaped = false;
        let mut end = None;
        for (i, ch) in after.char_indices() {
            if let Some(q) = quote {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                }
                continue;
            }
            if escaped {
                escaped = false;
                continue;
            }
            match ch {
                '\\' => escaped = true,
                '"' | '\'' => quote = Some(ch),
                '(' => depth_p += 1,
                ')' => {
                    depth_p -= 1;
                    if depth_p == 0 {
                        end = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else {
            out.push_str(&rest[idx..]);
            return out;
        };
        let inner = &after[..end];
        let mut comma = None;
        let mut d = 0i32;
        let mut br = 0i32;
        let mut quote: Option<char> = None;
        let mut escaped = false;
        for (i, ch) in inner.char_indices() {
            if let Some(q) = quote {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                }
                continue;
            }
            if escaped {
                escaped = false;
                continue;
            }
            match ch {
                '\\' => escaped = true,
                '"' | '\'' => quote = Some(ch),
                '(' => d += 1,
                ')' => d -= 1,
                '[' => br += 1,
                ']' => br -= 1,
                ',' if d == 0 && br == 0 => {
                    comma = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let (name_part, fallback) = match comma {
            Some(c) => (&inner[..c], Some(&inner[c + 1..])),
            None => (inner, None),
        };
        let name = name_part.trim().to_ascii_lowercase();
        let known_zero = name.starts_with("safe-area-")
            || name.starts_with("viewport-segment-")
            || name.starts_with("keyboard-inset-")
            || name.starts_with("titlebar-area-");
        if let Some(fb) = fallback {
            out.push_str(&expand_envs_depth(fb.trim(), depth + 1));
        } else if known_zero {
            out.push_str("0px");
        } else {
            out.push_str(&rest[idx..idx + 4 + end + 1]);
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn resolve_value(raw: &str, style: &ComputedStyle) -> String {
    let mut expanded = expand_envs_depth(&expand_vars(raw, &style.custom), 0);
    if expanded.to_ascii_lowercase().contains("currentcolor") {
        let c = style.color;
        let replacement = if c.a == 255 {
            format!("rgb({},{},{})", c.r, c.g, c.b)
        } else {
            format!(
                "rgba({},{},{},{})",
                c.r,
                c.g,
                c.b,
                c.a as f32 / 255.0
            )
        };
        expanded = replace_ci(&expanded, "currentcolor", &replacement);
    }
    expanded
}

#[derive(Clone, Copy)]
enum StopPosition {
    Pct(f32),
    Px(f32),
}

struct RawColorStop {
    color: Color,
    pct: Option<f32>,
    px: Option<f32>,
}

fn parse_stop_position(
    token: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<StopPosition> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(pct) = t.strip_suffix('%') {
        let v = parse_number(pct)?;
        if !v.is_finite() {
            return None;
        }
        return Some(StopPosition::Pct((v / 100.0).clamp(0.0, 1.0)));
    }
    let len = parse_length(t)?;
    let px = ctx.len(&len, style, 0.0);
    if !px.is_finite() {
        return None;
    }
    Some(StopPosition::Px(px))
}

fn raw_stop(color: Color, pos: Option<StopPosition>) -> RawColorStop {
    match pos {
        Some(StopPosition::Pct(v)) => RawColorStop {
            color,
            pct: Some(v),
            px: None,
        },
        Some(StopPosition::Px(v)) => RawColorStop {
            color,
            pct: None,
            px: Some(v),
        },
        None => RawColorStop {
            color,
            pct: None,
            px: None,
        },
    }
}

fn parse_color_stop_arg(
    arg: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<Vec<RawColorStop>> {
    let tokens = split_value_tokens(arg);
    let color = parse_color(tokens.first()?.trim())?;
    let mut positions: Vec<StopPosition> = Vec::new();
    for tok in &tokens[1..] {
        if tok.trim().is_empty() {
            continue;
        }
        positions.push(parse_stop_position(tok, style, ctx)?);
    }
    if positions.len() > 2 {
        return None;
    }
    match positions.len() {
        0 => Some(vec![raw_stop(color, None)]),
        1 => Some(vec![raw_stop(color, Some(positions[0]))]),
        _ => Some(vec![
            raw_stop(color, Some(positions[0])),
            raw_stop(color, Some(positions[1])),
        ]),
    }
}

fn resolve_radial_length(
    token: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<f32> {
    let len = parse_length(token.trim())?;
    let px = ctx.len(&len, style, 0.0);
    if px.is_finite() && px >= 0.0 {
        Some(px)
    } else {
        None
    }
}

fn radial_position_pct(
    len: &Length,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> f32 {
    match len {
        Length::Percent(v) => *v,
        other => {
            let px = ctx.len(other, style, 0.0);
            if px.is_finite() {
                px
            } else {
                50.0
            }
        }
    }
}

fn parse_radial_prelude(
    first: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<RadialSpec> {
    let tokens = split_value_tokens(first);
    if tokens.is_empty() {
        return None;
    }
    let mut spec = RadialSpec::default();
    let mut saw_shape = false;
    let mut saw_extent = false;
    let mut saw_at = false;
    let mut explicit: Vec<f32> = Vec::new();
    let mut i = 0usize;
    while i < tokens.len() {
        let t = tokens[i].trim();
        if t.is_empty() {
            i += 1;
            continue;
        }
        let lower = t.to_ascii_lowercase();
        match lower.as_str() {
            "circle" => {
                if saw_shape || saw_at {
                    return None;
                }
                spec.circle = true;
                saw_shape = true;
                i += 1;
                continue;
            }
            "ellipse" => {
                if saw_shape || saw_at {
                    return None;
                }
                spec.circle = false;
                saw_shape = true;
                i += 1;
                continue;
            }
            "closest-side" | "farthest-side" | "closest-corner" | "farthest-corner" => {
                if saw_extent || saw_at || !explicit.is_empty() {
                    return None;
                }
                spec.extent = match lower.as_str() {
                    "closest-side" => RadialExtent::ClosestSide,
                    "farthest-side" => RadialExtent::FarthestSide,
                    "closest-corner" => RadialExtent::ClosestCorner,
                    _ => RadialExtent::FarthestCorner,
                };
                saw_extent = true;
                i += 1;
                continue;
            }
            "at" => {
                if saw_at {
                    return None;
                }
                saw_at = true;
                i += 1;
                if i >= tokens.len() {
                    return None;
                }
                let remaining = &tokens[i..];
                let pos = parse_background_position_tokens(remaining)?;
                spec.center_x_pct = radial_position_pct(&pos.0, style, ctx);
                spec.center_y_pct = radial_position_pct(&pos.1, style, ctx);
                i = tokens.len();
                continue;
            }
            _ => {}
        }
        if !saw_at && !saw_extent && explicit.len() < 2 {
            if let Some(px) = resolve_radial_length(t, style, ctx) {
                explicit.push(px);
                i += 1;
                continue;
            }
        }
        return None;
    }
    if !explicit.is_empty() {
        if saw_extent || !saw_shape {
            return None;
        }
        if spec.circle {
            if explicit.len() != 1 {
                return None;
            }
            spec.extent = RadialExtent::ExplicitPx(explicit[0], explicit[0]);
        } else {
            if explicit.len() != 2 {
                return None;
            }
            spec.extent = RadialExtent::ExplicitPx(explicit[0], explicit[1]);
        }
    }
    Some(spec)
}

fn parse_gradient_with_ctx(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<Gradient> {
    let candidates: [(&str, bool, bool); 4] = [
        ("repeating-linear-gradient", false, true),
        ("linear-gradient", false, false),
        ("repeating-radial-gradient", true, true),
        ("radial-gradient", true, false),
    ];
    let mut matched: Option<(&str, bool, bool)> = None;
    for (name, is_radial, is_repeating) in candidates {
        if let Some(inner) = strip_balanced_fn(value, name) {
            matched = Some((inner, is_radial, is_repeating));
            break;
        }
    }
    let (inner, is_radial, is_repeating) = matched?;
    let args = split_args(inner);
    if args.len() < 2 {
        return None;
    }
    let mut angle_deg = 180.0_f32;
    let mut radial_spec: Option<RadialSpec> = None;
    let mut stop_args: &[&str] = &args[..];
    if is_radial {
        let first = args[0].trim();
        if parse_color_stop_arg(first, style, ctx).is_none() {
            let spec = parse_radial_prelude(first, style, ctx)?;
            radial_spec = Some(spec);
            stop_args = &args[1..];
        }
    } else {
        let first = args[0].trim();
        let first_lc = first.to_ascii_lowercase();
        if let Some(deg) = first_lc.strip_suffix("deg").and_then(parse_number) {
            angle_deg = deg;
            stop_args = &args[1..];
        } else if first_lc.starts_with("to ") {
            let dir = first_lc[3..].trim();
            angle_deg = match dir {
                "top" => 0.0,
                "right" => 90.0,
                "bottom" => 180.0,
                "left" => 270.0,
                "top right" | "right top" => 45.0,
                "bottom right" | "right bottom" => 135.0,
                "bottom left" | "left bottom" => 225.0,
                "top left" | "left top" => 315.0,
                _ => 180.0,
            };
            stop_args = &args[1..];
        }
    }
    if stop_args.len() < 2 {
        return None;
    }
    let mut raw_stops: Vec<RawColorStop> = Vec::new();
    for arg in stop_args {
        if let Some(stops) = parse_color_stop_arg(arg, style, ctx) {
            raw_stops.extend(stops);
        }
    }
    if raw_stops.len() < 2 {
        return None;
    }
    let n = raw_stops.len();
    let mut known: Vec<Option<f32>> = raw_stops.iter().map(|r| r.pct).collect();
    if known[0].is_none() {
        known[0] = Some(0.0);
    }
    if known[n - 1].is_none() {
        known[n - 1] = Some(1.0);
    }
    let mut i = 0usize;
    while i < n {
        if known[i].is_none() {
            let start_i = i - 1;
            let mut j = i;
            while j < n && known[j].is_none() {
                j += 1;
            }
            let a = known[start_i].unwrap_or(0.0);
            let b = known[j].unwrap_or(1.0);
            let steps = (j - start_i) as f32;
            for (k, slot) in known.iter_mut().enumerate().take(j).skip(start_i + 1) {
                *slot = Some(a + (b - a) * (k - start_i) as f32 / steps);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    let mut offsets: Vec<f32> = known.into_iter().map(|o| o.unwrap_or(0.0)).collect();
    let mut px_positions: Vec<Option<f32>> = Vec::with_capacity(n);
    let mut prev = 0.0_f32;
    for idx in 0..n {
        if let Some(px) = raw_stops[idx].px {
            offsets[idx] = prev;
            px_positions.push(Some(px));
        } else {
            prev = offsets[idx];
            px_positions.push(None);
        }
    }
    let stops = raw_stops
        .into_iter()
        .zip(offsets)
        .zip(px_positions)
        .map(|((r, offset), px)| ColorStop {
            offset,
            color: r.color,
            px,
        })
        .collect();
    let kind = if is_radial {
        let spec = radial_spec.unwrap_or_default();
        if is_repeating {
            GradientKind::RepeatingRadial(spec)
        } else {
            GradientKind::Radial(spec)
        }
    } else if is_repeating {
        GradientKind::RepeatingLinear
    } else {
        GradientKind::Linear
    };
    Some(Gradient {
        angle_deg,
        kind,
        stops,
    })
}

#[allow(dead_code)]
fn parse_gradient(value: &str) -> Option<Gradient> {
    let style = ComputedStyle::initial();
    let parent = ComputedStyle::initial();
    let ctx = ResolveCtx {
        parent: &parent,
        root_font_size: 16.0,
        vp: Viewport {
            width: 1280.0,
            height: 800.0,
        },
        el: None,
    };
    parse_gradient_with_ctx(value, &style, &ctx)
}

struct BorderSideTokens {
    style: Option<BorderStyle>,
    width: Option<f32>,
    color: Option<Color>,
}

fn parse_border_side_tokens(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> BorderSideTokens {
    let mut out = BorderSideTokens {
        style: None,
        width: None,
        color: None,
    };
    for token in split_value_tokens(value) {
        if let Some(st) = parse_border_style_token(token) {
            out.style = Some(st);
            continue;
        }
        if let Some(w) = parse_border_width_token(token, style, ctx) {
            out.width = Some(w);
            continue;
        }
        if let Some(c) = resolve_color_value(token, style) {
            out.color = Some(c);
        }
    }
    out
}

fn expand_four<T: Copy>(vals: &[T]) -> Option<[T; 4]> {
    match vals.len() {
        1 => Some([vals[0]; 4]),
        2 => Some([vals[0], vals[1], vals[0], vals[1]]),
        3 => Some([vals[0], vals[1], vals[2], vals[1]]),
        4 => Some([vals[0], vals[1], vals[2], vals[3]]),
        _ => None,
    }
}

fn border_shorthand_sides(prop: &str) -> &'static [BorderSide] {
    match prop {
        "border" => &[
            BorderSide::Top,
            BorderSide::Right,
            BorderSide::Bottom,
            BorderSide::Left,
        ],
        "border-top" | "border-block-start" => &[BorderSide::Top],
        "border-right" | "border-inline-end" => &[BorderSide::Right],
        "border-bottom" | "border-block-end" => &[BorderSide::Bottom],
        "border-left" | "border-inline-start" => &[BorderSide::Left],
        "border-block" => &[BorderSide::Top, BorderSide::Bottom],
        "border-inline" => &[BorderSide::Left, BorderSide::Right],
        _ => &[],
    }
}

fn apply_border_shorthand_sides(
    style: &mut ComputedStyle,
    sides: &[BorderSide],
    value: &str,
    ctx: &ResolveCtx,
) {
    let tokens = parse_border_side_tokens(value, style, ctx);
    let current_color = style.color;
    for side in sides {
        style.set_border_side_shorthand(
            *side,
            tokens.style,
            tokens.width,
            tokens.color,
            current_color,
        );
    }
}

fn border_longhand_target(prop: &str) -> Option<(BorderSide, &'static str)> {
    let (base, kind) = if let Some(b) = prop.strip_suffix("-width") {
        (b, "width")
    } else if let Some(b) = prop.strip_suffix("-style") {
        (b, "style")
    } else if let Some(b) = prop.strip_suffix("-color") {
        (b, "color")
    } else {
        return None;
    };
    let side = match base {
        "border-top" | "border-block-start" => BorderSide::Top,
        "border-right" | "border-inline-end" => BorderSide::Right,
        "border-bottom" | "border-block-end" => BorderSide::Bottom,
        "border-left" | "border-inline-start" => BorderSide::Left,
        _ => return None,
    };
    Some((side, kind))
}

/// Returns true when `clip: rect(...)` describes a zero-area clipping region,
/// as used by visually-hidden rules (`.hidden`, `.clip`).
fn clip_rect_is_empty(value: &str, style: &ComputedStyle, ctx: &ResolveCtx) -> bool {
    let Some(inner) = strip_fn(value, "rect") else {
        return false;
    };
    let mut parts: Vec<&str> = Vec::new();
    for chunk in split_args(inner) {
        parts.extend(split_value_tokens(chunk));
    }
    if parts.len() != 4 {
        return false;
    }
    let mut vals = [0.0_f32; 4];
    for (i, part) in parts.iter().enumerate() {
        let p = part.trim();
        if p.eq_ignore_ascii_case("auto") {
            return false;
        }
        let Some(len) = parse_length(p) else {
            return false;
        };
        vals[i] = ctx.len(&len, style, 0.0);
    }
    let [top, right, bottom, left] = vals;
    top >= bottom || left >= right
}

fn css_length_has_percent(len: &Length) -> bool {
    match len {
        Length::Percent(_) => true,
        Length::Min(values) | Length::Max(values) => values.iter().any(css_length_has_percent),
        Length::Clamp(a, b, c) => {
            css_length_has_percent(a) || css_length_has_percent(b) || css_length_has_percent(c)
        }
        Length::Calc(terms) => terms.iter().any(|(_, l)| css_length_has_percent(l)),
        _ => false,
    }
}

/// Find url() tokens outside of comments, strings and longer identifiers.
/// Quoted and escaped parentheses belong to the URL payload.
fn css_urls(css: &str) -> impl Iterator<Item = (std::ops::Range<usize>, &str)> {
    let mut chars = css.char_indices().peekable();
    std::iter::from_fn(move || {
        let mut quote = None;
        let mut url_start = None;
        while let Some((i, ch)) = chars.next() {
            if ch == '\\' {
                chars.next();
                continue;
            }
            if let Some(q) = quote {
                if ch == q {
                    quote = None;
                }
                continue;
            }
            match ch {
                '"' | '\'' => quote = Some(ch),
                '/' if url_start.is_none() && chars.next_if(|&(_, c)| c == '*').is_some() => {
                    while let Some((_, c)) = chars.next() {
                        if c == '*' && chars.next_if(|&(_, c)| c == '/').is_some() {
                            break;
                        }
                    }
                }
                '(' => {
                    // A nested function, e.g. url(var(--image)), still needs substitution.
                    url_start = None;
                    if i >= 3
                        && css.as_bytes()[i - 3..i].eq_ignore_ascii_case(b"url")
                        && !css[..i - 3].ends_with(|c| is_ident_char(c, false))
                    {
                        url_start = Some(i - 3);
                    }
                }
                ')' => {
                    let Some(start) = url_start.take() else { continue };
                    if let Some(raw) = url_payload(&css[start..=i]) {
                        return Some((start..i + 1, raw));
                    }
                }
                _ => {}
            }
        }
        None
    })
}

/// Resolve URLs once against the final stylesheet location before inlining.
/// Local SVG references and data URLs must survive unchanged.
pub fn resolve_stylesheet_urls(css: &str, base: &crate::url::Url) -> String {
    let mut out = String::new();
    let mut copied = 0;
    for (range, raw) in css_urls(css) {
        if raw.starts_with('#') || raw.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("data:")) {
            continue;
        }
        let Ok(url) = base.join(&unescape_css_string(raw)) else { continue };
        if !matches!(url.scheme.as_str(), "http" | "https") {
            continue;
        }
        out.push_str(&css[copied..range.start]);
        out.push_str("url(\"");
        out.push_str(&url.to_string());
        out.push_str("\")");
        copied = range.end;
    }
    out.push_str(&css[copied..]);
    out
}

/// Extract the URL payload from a single `url(...)` token. Quoted and unquoted
/// forms are accepted; surrounding whitespace is trimmed outside quotes.
fn url_payload(token: &str) -> Option<&str> {
    let t = token.trim();
    if !t.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("url(")) || !t.ends_with(')') {
        return None;
    }
    let inner = t[4..t.len() - 1].trim();
    if inner.is_empty() {
        return None;
    }
    let unquoted = if inner.len() >= 2
        && ((inner.starts_with('"') && inner.ends_with('"'))
            || (inner.starts_with('\'') && inner.ends_with('\'')))
    {
        &inner[1..inner.len() - 1]
    } else {
        inner
    };
    if unquoted.is_empty() {
        None
    } else {
        Some(unquoted)
    }
}

fn parse_url_function(token: &str) -> Option<String> {
    url_payload(token).map(str::to_owned)
}

/// Tokenize a background shorthand layer, respecting quotes/parens and
/// splitting a top-level `/` into its own token even when it has no spaces.
fn split_background_tokens(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in value.chars() {
        if let Some(q) = quote {
            current.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if escaped {
            escaped = false;
            current.push(ch);
            continue;
        }
        match ch {
            '\\' => {
                escaped = true;
                current.push(ch);
            }
            '"' | '\'' => {
                quote = Some(ch);
                current.push(ch);
            }
            '(' | '[' => {
                depth += 1;
                current.push(ch);
            }
            ')' | ']' => {
                depth = (depth - 1).max(0);
                current.push(ch);
            }
            '/' if depth == 0 => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
                out.push("/".to_string());
            }
            c if c.is_whitespace() && depth == 0 => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn is_background_repeat_keyword(token: &str) -> bool {
    matches!(
        token,
        "repeat" | "repeat-x" | "repeat-y" | "no-repeat" | "space" | "round"
    )
}

fn parse_background_repeat_value(value: &str) -> Option<BackgroundRepeat> {
    let tokens = split_value_tokens(value);
    if tokens.is_empty() || tokens.len() > 2 {
        return None;
    }
    let first = tokens[0].trim().to_ascii_lowercase();
    if tokens.len() == 1 {
        return Some(match first.as_str() {
            "repeat" | "space" | "round" => BackgroundRepeat::Repeat,
            "repeat-x" => BackgroundRepeat::RepeatX,
            "repeat-y" => BackgroundRepeat::RepeatY,
            "no-repeat" => BackgroundRepeat::NoRepeat,
            _ => return None,
        });
    }
    let second = tokens[1].trim().to_ascii_lowercase();
    let axis = |t: &str| -> Option<bool> {
        match t {
            "repeat" | "space" | "round" => Some(true),
            "no-repeat" => Some(false),
            _ => None,
        }
    };
    match (axis(&first)?, axis(&second)?) {
        (true, true) => Some(BackgroundRepeat::Repeat),
        (true, false) => Some(BackgroundRepeat::RepeatX),
        (false, true) => Some(BackgroundRepeat::RepeatY),
        (false, false) => Some(BackgroundRepeat::NoRepeat),
    }
}

fn parse_background_size_value(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<BackgroundSize> {
    let tokens = split_value_tokens(value);
    if tokens.is_empty() || tokens.len() > 2 {
        return None;
    }
    let percent_part = |token: &str| -> Option<f32> {
        let t = token.trim();
        let num = t.strip_suffix('%')?;
        let v = parse_number(num)?;
        if v.is_finite() && v >= 0.0 {
            Some(v)
        } else {
            None
        }
    };
    if tokens.len() == 1 {
        if let Some(w) = percent_part(tokens[0]) {
            return Some(BackgroundSize::Percent(w, 100.0));
        }
    } else if let (Some(w), Some(h)) = (percent_part(tokens[0]), percent_part(tokens[1])) {
        return Some(BackgroundSize::Percent(w, h));
    }
    if tokens.len() == 1 {
        match tokens[0].trim().to_ascii_lowercase().as_str() {
            "auto" => return Some(BackgroundSize::Auto),
            "cover" => return Some(BackgroundSize::Cover),
            "contain" => return Some(BackgroundSize::Contain),
            _ => {}
        }
    }
    let parse_part = |token: &str| -> Option<Option<f32>> {
        if token.trim().eq_ignore_ascii_case("auto") {
            return Some(None);
        }
        let len = parse_length(token)?;
        if css_length_has_percent(&len) {
            return Some(None);
        }
        let px = ctx.len(&len, style, 0.0);
        if px.is_finite() && px >= 0.0 {
            Some(Some(px))
        } else {
            None
        }
    };
    if tokens.len() == 1 {
        return Some(match parse_part(tokens[0])? {
            Some(v) => BackgroundSize::Explicit(v, v),
            None => BackgroundSize::Auto,
        });
    }
    let width = parse_part(tokens[0])?;
    let height = parse_part(tokens[1])?;
    Some(match (width, height) {
        (Some(w), Some(h)) => BackgroundSize::Explicit(w, h),
        _ => BackgroundSize::Auto,
    })
}

fn is_background_position_keyword(token: &str) -> bool {
    matches!(token, "left" | "right" | "top" | "bottom" | "center")
}

fn background_position_keyword_length(token: &str) -> Option<Length> {
    match token {
        "left" | "top" => Some(Length::Px(0.0)),
        "center" => Some(Length::Percent(50.0)),
        "right" | "bottom" => Some(Length::Percent(100.0)),
        _ => None,
    }
}

fn background_position_token_length(token: &str) -> Option<Length> {
    let lower = token.trim().to_ascii_lowercase();
    background_position_keyword_length(&lower).or_else(|| parse_length(token))
}

fn parse_background_position_tokens(tokens: &[&str]) -> Option<(Length, Length)> {
    if tokens.is_empty() || tokens.len() > 2 {
        return None;
    }
    if tokens.len() == 1 {
        let lower = tokens[0].trim().to_ascii_lowercase();
        if matches!(lower.as_str(), "top" | "bottom") {
            return Some((
                Length::Percent(50.0),
                background_position_keyword_length(&lower)?,
            ));
        }
        let x = background_position_token_length(tokens[0])?;
        return Some((x, Length::Percent(50.0)));
    }
    let first_lower = tokens[0].trim().to_ascii_lowercase();
    let second_lower = tokens[1].trim().to_ascii_lowercase();
    if matches!(first_lower.as_str(), "top" | "bottom") {
        let x = background_position_token_length(tokens[1])?;
        let y = background_position_keyword_length(&first_lower)?;
        return Some((x, y));
    }
    let x = background_position_token_length(tokens[0])?;
    let y = background_position_token_length(tokens[1])?;
    // Allow the explicit "center right"/"center left" order as an x keyword
    // following center, matching common authored CSS.
    if first_lower == "center" && matches!(second_lower.as_str(), "left" | "right") {
        return Some((y, x));
    }
    Some((x, y))
}

fn parse_background_position_value(value: &str) -> Option<(Length, Length)> {
    let tokens = split_value_tokens(value);
    let refs: Vec<&str> = tokens
        .iter()
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .collect();
    parse_background_position_tokens(&refs)
}

fn parse_background_image_token(
    layer: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<BackgroundImage> {
    let layer = layer.trim();
    if layer.is_empty() {
        return None;
    }
    let mut url: Option<String> = None;
    let mut saw_gradient = false;
    let mut gradient: Option<Gradient> = None;
    let mut none_flag = false;
    for token in split_background_tokens(layer) {
        let trimmed = token.trim();
        if trimmed.is_empty() || trimmed == "/" {
            continue;
        }
        if trimmed.eq_ignore_ascii_case("none") {
            none_flag = true;
            continue;
        }
        if trimmed
            .get(..4)
            .is_some_and(|p| p.eq_ignore_ascii_case("url("))
        {
            if url.is_none() {
                url = parse_url_function(trimmed);
            }
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("gradient(") {
            saw_gradient = true;
            if gradient.is_none() {
                gradient = parse_gradient_with_ctx(trimmed, style, ctx);
            }
        }
    }
    if let Some(u) = url {
        Some(BackgroundImage::Url(u))
    } else if saw_gradient {
        gradient.map(BackgroundImage::Gradient)
    } else if none_flag {
        Some(BackgroundImage::None)
    } else {
        None
    }
}

fn parse_background_image_list(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<Vec<BackgroundImage>> {
    let mut out = Vec::new();
    for layer in split_top_level_commas(value) {
        let layer = layer.trim();
        if layer.is_empty() {
            continue;
        }
        if let Some(image) = parse_background_image_token(layer, style, ctx) {
            out.push(image);
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_background_size_list(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<Vec<BackgroundSize>> {
    let mut out = Vec::new();
    for part in split_top_level_commas(value) {
        let t = part.trim();
        if t.is_empty() {
            continue;
        }
        out.push(parse_background_size_value(t, style, ctx)?);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_background_repeat_list(value: &str) -> Option<Vec<BackgroundRepeat>> {
    let mut out = Vec::new();
    for part in split_top_level_commas(value) {
        let t = part.trim();
        if t.is_empty() {
            continue;
        }
        out.push(parse_background_repeat_value(t)?);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_background_position_list(value: &str) -> Option<Vec<(Length, Length)>> {
    let mut out = Vec::new();
    for part in split_top_level_commas(value) {
        let t = part.trim();
        if t.is_empty() {
            continue;
        }
        out.push(parse_background_position_value(t)?);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Keep the legacy single-value background fields populated from the first
/// relevant layer (first URL if any, else first gradient, else the first
/// layer) while `background_layers` is the multi-layer source of truth.
fn sync_background_scalars(style: &mut ComputedStyle) {
    let url_idx = style
        .background_layers
        .iter()
        .position(|l| matches!(l.image, BackgroundImage::Url(_)));
    let grad_idx = style
        .background_layers
        .iter()
        .position(|l| matches!(l.image, BackgroundImage::Gradient(_)));
    let selected = if let Some(idx) = url_idx {
        if let BackgroundImage::Url(u) = &style.background_layers[idx].image {
            style.background_image_url = Some(u.clone());
        }
        style.background_gradient = None;
        Some(idx)
    } else if let Some(idx) = grad_idx {
        if let BackgroundImage::Gradient(g) = &style.background_layers[idx].image {
            style.background_gradient = Some(g.clone());
        }
        style.background_image_url = None;
        Some(idx)
    } else {
        style.background_image_url = None;
        style.background_gradient = None;
        if style.background_layers.is_empty() {
            None
        } else {
            Some(0)
        }
    };
    if let Some(idx) = selected {
        style.background_size = style.background_layers[idx].size;
        style.background_repeat = style.background_layers[idx].repeat;
        style.background_position = style.background_layers[idx].position.clone();
    } else {
        style.background_size = BackgroundSize::Auto;
        style.background_repeat = BackgroundRepeat::Repeat;
        style.background_position = (Length::Px(0.0), Length::Px(0.0));
    }
}

fn rebuild_background_layers(style: &mut ComputedStyle) {
    let (bg_images, bg_sizes, bg_repeats, bg_positions) = match style.bg_lists.as_deref() {
        Some(lists) => (
            lists.images.clone(),
            lists.sizes.clone(),
            lists.repeats.clone(),
            lists.positions.clone(),
        ),
        None => (None, None, None, None),
    };
    let image_count = bg_images.as_ref().map(|l| l.len()).unwrap_or(0);
    let other_count = bg_sizes
        .as_ref()
        .map(|l| l.len())
        .unwrap_or(0)
        .max(bg_repeats.as_ref().map(|l| l.len()).unwrap_or(0))
        .max(bg_positions.as_ref().map(|l| l.len()).unwrap_or(0));
    let count = if bg_images.is_some() {
        image_count
    } else {
        other_count
    };
    let mut layers = Vec::with_capacity(count);
    for i in 0..count {
        let image = bg_images
            .as_ref()
            .filter(|l| !l.is_empty())
            .map(|l| l[i % l.len()].clone())
            .unwrap_or(BackgroundImage::None);
        let size = bg_sizes
            .as_ref()
            .filter(|l| !l.is_empty())
            .map(|l| l[i % l.len()])
            .unwrap_or(BackgroundSize::Auto);
        let repeat = bg_repeats
            .as_ref()
            .filter(|l| !l.is_empty())
            .map(|l| l[i % l.len()])
            .unwrap_or(BackgroundRepeat::Repeat);
        let position = bg_positions
            .as_ref()
            .filter(|l| !l.is_empty())
            .map(|l| l[i % l.len()].clone())
            .unwrap_or((Length::Px(0.0), Length::Px(0.0)));
        layers.push(BackgroundLayer {
            image,
            size,
            repeat,
            position,
        });
    }
    style.background_layers = layers;
    sync_background_scalars(style);
}

fn update_bg_lists(
    style: &mut ComputedStyle,
    update: impl FnOnce(&mut BackgroundLists),
) {
    let mut lists = style
        .bg_lists
        .take()
        .map(|b| *b)
        .unwrap_or_default();
    update(&mut lists);
    if lists.images.is_none()
        && lists.sizes.is_none()
        && lists.repeats.is_none()
        && lists.positions.is_none()
    {
        style.bg_lists = None;
    } else {
        style.bg_lists = Some(Box::new(lists));
    }
    rebuild_background_layers(style);
}

fn apply_background_image_list(style: &mut ComputedStyle, images: Vec<BackgroundImage>) {
    if images.is_empty() {
        return;
    }
    update_bg_lists(style, |lists| lists.images = Some(images));
}

fn apply_background_size_list(style: &mut ComputedStyle, sizes: Vec<BackgroundSize>) {
    if sizes.is_empty() {
        return;
    }
    update_bg_lists(style, |lists| lists.sizes = Some(sizes));
}

fn apply_background_repeat_list(style: &mut ComputedStyle, repeats: Vec<BackgroundRepeat>) {
    if repeats.is_empty() {
        return;
    }
    update_bg_lists(style, |lists| lists.repeats = Some(repeats));
}

fn apply_background_position_list(
    style: &mut ComputedStyle,
    positions: Vec<(Length, Length)>,
) {
    if positions.is_empty() {
        return;
    }
    update_bg_lists(style, |lists| lists.positions = Some(positions));
}

#[derive(Default)]
struct ParsedBackgroundLayer {
    url: Option<String>,
    gradient: Option<Gradient>,
    color: Option<Color>,
    size: Option<BackgroundSize>,
    repeat: Option<BackgroundRepeat>,
    position: Option<(Length, Length)>,
}

fn parse_background_layer(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> ParsedBackgroundLayer {
    let mut out = ParsedBackgroundLayer::default();
    let tokens = split_background_tokens(value);
    let mut consumed = vec![false; tokens.len()];

    // `background-position / background-size`: consume up to two size tokens
    // immediately after the top-level slash.
    let mut i = 0usize;
    while i < tokens.len() {
        if tokens[i] == "/" {
            consumed[i] = true;
            let mut size_tokens = Vec::new();
            let mut j = i + 1;
            while j < tokens.len() && size_tokens.len() < 2 {
                let lower = tokens[j].to_ascii_lowercase();
                let valid = matches!(lower.as_str(), "auto" | "cover" | "contain")
                    || parse_length(&tokens[j]).is_some();
                if !valid {
                    break;
                }
                consumed[j] = true;
                size_tokens.push(tokens[j].clone());
                j += 1;
                if matches!(lower.as_str(), "cover" | "contain") {
                    break;
                }
            }
            if !size_tokens.is_empty() {
                if let Some(size) = parse_background_size_value(&size_tokens.join(" "), style, ctx) {
                    out.size = Some(size);
                }
            }
            i = j;
            continue;
        }
        i += 1;
    }

    let mut repeat_tokens: Vec<String> = Vec::new();
    let mut position_tokens: Vec<String> = Vec::new();
    for (idx, raw) in tokens.iter().enumerate() {
        if consumed[idx] {
            continue;
        }
        let token = raw.trim();
        if token.is_empty() || token == "/" {
            continue;
        }
        if token
            .get(..4)
            .is_some_and(|p| p.eq_ignore_ascii_case("url("))
        {
            if out.url.is_none() {
                out.url = parse_url_function(token);
            }
            continue;
        }
        let lower = token.to_ascii_lowercase();
        if lower.contains("gradient(") {
            if out.gradient.is_none() {
                out.gradient = parse_gradient_with_ctx(token, style, ctx);
            }
            continue;
        }
        if is_background_repeat_keyword(&lower) {
            if repeat_tokens.len() < 2 {
                repeat_tokens.push(lower);
            }
            continue;
        }
        if let Some(color) = resolve_color_value(token, style) {
            out.color = Some(color);
            continue;
        }
        if is_background_position_keyword(&lower) || parse_length(token).is_some() {
            position_tokens.push(token.to_string());
            continue;
        }
        // Unsupported shorthand parts (attachment/origin/clip/none) are ignored.
    }
    if !repeat_tokens.is_empty() {
        out.repeat = parse_background_repeat_value(&repeat_tokens.join(" "));
    }
    if !position_tokens.is_empty() {
        let refs: Vec<&str> = position_tokens.iter().map(String::as_str).collect();
        out.position = parse_background_position_tokens(&refs);
    }
    if out.url.is_some() {
        out.gradient = None;
    }
    out
}

const ALL_PROPERTY_NAMES: &[&str] = &[
    "color",
    "background",
    "background-clip",
    "margin",
    "padding",
    "outline",
    "outline-offset",
    "border",
    "border-radius",
    "border-collapse",
    "border-spacing",
    "width",
    "height",
    "min-width",
    "max-width",
    "min-height",
    "max-height",
    "box-sizing",
    "top",
    "right",
    "bottom",
    "left",
    "display",
    "position",
    "float",
    "clear",
    "visibility",
    "pointer-events",
    "overflow",
    "vertical-align",
    "text-align",
    "text-transform",
    "text-decoration",
    "white-space",
    "word-break",
    "overflow-wrap",
    "line-height",
    "letter-spacing",
    "font",
    "font-variant",
    "cursor",
    "list-style",
    "opacity",
    "transform",
    "aspect-ratio",
    "content",
    "box-shadow",
    "text-shadow",
    "filter",
    "stroke",
    "fill",
    "stroke-width",
    "stroke-dasharray",
    "stroke-dashoffset",
    "r",
    "flex",
    "flex-direction",
    "flex-wrap",
    "flex-grow",
    "flex-shrink",
    "flex-basis",
    "justify-content",
    "align-items",
    "align-self",
    "align-content",
    "justify-items",
    "justify-self",
    "gap",
    "row-gap",
    "column-gap",
    "grid-template-columns",
    "grid-template-rows",
    "grid-template-areas",
    "grid-column-start",
    "grid-column-end",
    "grid-row-start",
    "grid-row-end",
    "grid-column",
    "grid-row",
    "grid-area",
    "animation",
    "transition",
    "object-fit",
    "object-position",
    "transform-origin",
    "text-overflow",
    "user-select",
    "appearance",
    "touch-action",
    "will-change",
    "text-wrap",
    "counter-reset",
    "counter-increment",
    "counter-set",
    "text-size-adjust",
    "line-clamp",
];

fn reset_all_properties(style: &mut ComputedStyle, parent: &ComputedStyle, mode: WideMode) {
    for prop in ALL_PROPERTY_NAMES {
        apply_wide_keyword(style, prop, parent, mode);
    }
}

fn apply_declaration(style: &mut ComputedStyle, prop: &str, raw_value: &str, ctx: &ResolveCtx) {
    let lower = raw_value.trim().to_ascii_lowercase();
    if prop == "all" {
        match lower.as_str() {
            "inherit" => reset_all_properties(style, ctx.parent, WideMode::Inherit),
            "initial" => reset_all_properties(style, ctx.parent, WideMode::Initial),
            "unset" | "revert" | "revert-layer" => {
                reset_all_properties(style, ctx.parent, WideMode::Unset)
            }
            _ => {}
        }
        return;
    }
    match lower.as_str() {
        "inherit" => apply_wide_keyword(style, prop, ctx.parent, WideMode::Inherit),
        "initial" => apply_wide_keyword(style, prop, ctx.parent, WideMode::Initial),
        "unset" | "revert" | "revert-layer" => {
            apply_wide_keyword(style, prop, ctx.parent, WideMode::Unset)
        }
        _ => apply_property(style, prop, raw_value, ctx),
    }
}

fn parse_object_fit(value: &str) -> Option<ObjectFit> {
    Some(match value.trim().to_ascii_lowercase().as_str() {
        "fill" => ObjectFit::Fill,
        "contain" => ObjectFit::Contain,
        "cover" => ObjectFit::Cover,
        "none" => ObjectFit::None,
        "scale-down" => ObjectFit::ScaleDown,
        _ => return None,
    })
}

fn parse_text_overflow(value: &str) -> Option<TextOverflow> {
    let tokens = split_value_tokens(value);
    if tokens.is_empty() || tokens.len() > 2 {
        return None;
    }
    let mut out = TextOverflow::Clip;
    for t in tokens {
        match t.trim().to_ascii_lowercase().as_str() {
            "clip" => {}
            "ellipsis" => out = TextOverflow::Ellipsis,
            _ => return None,
        }
    }
    Some(out)
}

fn parse_user_select(value: &str) -> Option<UserSelect> {
    Some(match value.trim().to_ascii_lowercase().as_str() {
        "auto" => UserSelect::Auto,
        "text" => UserSelect::Text,
        "none" => UserSelect::None,
        "all" => UserSelect::All,
        "contain" => UserSelect::Contain,
        _ => return None,
    })
}

fn parse_appearance(value: &str) -> Option<Appearance> {
    Some(match value.trim().to_ascii_lowercase().as_str() {
        "auto" => Appearance::Auto,
        "none" => Appearance::None,
        "textfield" => Appearance::Textfield,
        "button" => Appearance::Button,
        "menulist-button" | "menulist" => Appearance::MenulistButton,
        "checkbox" => Appearance::Checkbox,
        "radio" => Appearance::Radio,
        "searchfield" => Appearance::Searchfield,
        "textarea" => Appearance::Textarea,
        "push-button" => Appearance::PushButton,
        "slider-horizontal" => Appearance::SliderHorizontal,
        "square-button" => Appearance::SquareButton,
        "progress-bar" => Appearance::ProgressBar,
        _ => return None,
    })
}

fn parse_touch_action(value: &str) -> Option<TouchAction> {
    let tokens = split_value_tokens(value);
    if tokens.is_empty() {
        return None;
    }
    let mut out = None;
    for tok in tokens {
        let kind = match tok.trim().to_ascii_lowercase().as_str() {
            "auto" => TouchAction::Auto,
            "none" => TouchAction::None,
            "manipulation" => TouchAction::Manipulation,
            "pan-x" => TouchAction::PanX,
            "pan-y" => TouchAction::PanY,
            "pan-left" => TouchAction::PanLeft,
            "pan-right" => TouchAction::PanRight,
            "pan-up" => TouchAction::PanUp,
            "pan-down" => TouchAction::PanDown,
            "pinch-zoom" => TouchAction::PinchZoom,
            "double-tap-zoom" => TouchAction::DoubleTapZoom,
            _ => return None,
        };
        out = Some(kind);
    }
    out
}

fn valid_css_ident_token(tok: &str) -> bool {
    let t = tok.trim();
    !t.is_empty()
        && !t.starts_with(|c: char| c.is_ascii_digit())
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn parse_will_change(value: &str) -> Option<Vec<String>> {
    let v = value.trim();
    if v.eq_ignore_ascii_case("auto") {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    for part in split_top_level_commas(v) {
        let t = part.trim();
        if !valid_css_ident_token(t) {
            return None;
        }
        out.push(t.to_ascii_lowercase());
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_text_size_adjust(value: &str) -> Option<Option<f32>> {
    let v = value.trim();
    if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("auto") {
        return Some(None);
    }
    let pct = v.strip_suffix('%').map(str::trim).unwrap_or(v);
    let n = parse_number(pct)?;
    if n.is_finite() && n >= 0.0 {
        Some(Some(n))
    } else {
        None
    }
}

fn parse_line_clamp(value: &str) -> Option<Option<u32>> {
    let v = value.trim();
    if v.eq_ignore_ascii_case("none") {
        return Some(None);
    }
    let n = parse_number(v)?;
    if n.is_finite() && n >= 1.0 {
        Some(Some(n.round() as u32))
    } else {
        None
    }
}

fn parse_justify_token(token: &str) -> Option<JustifyContent> {
    Some(match token.trim().to_ascii_lowercase().as_str() {
        "center" => JustifyContent::Center,
        "flex-end" | "end" | "right" => JustifyContent::End,
        "space-between" => JustifyContent::SpaceBetween,
        "space-around" => JustifyContent::SpaceAround,
        "space-evenly" => JustifyContent::SpaceEvenly,
        "flex-start" | "start" | "left" | "stretch" | "normal" | "safe center"
        | "unsafe center" => JustifyContent::Start,
        _ => return None,
    })
}

fn parse_align_items_token(token: &str) -> Option<AlignItems> {
    Some(match token.trim().to_ascii_lowercase().as_str() {
        "center" | "safe center" | "unsafe center" => AlignItems::Center,
        "flex-end" | "end" => AlignItems::End,
        "flex-start" | "start" | "baseline" | "first baseline" | "last baseline" => {
            AlignItems::Start
        }
        "stretch" | "normal" | "auto" => AlignItems::Stretch,
        _ => return None,
    })
}

fn parse_align_self_token(token: &str) -> Option<AlignItems> {
    parse_align_items_token(token)
}

fn parse_font_variant_tokens(value: &str) -> Option<Vec<String>> {
    let tokens = split_value_tokens(value);
    if tokens.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for tok in &tokens {
        let t = tok.trim().to_ascii_lowercase();
        if t == "normal" {
            if tokens.len() == 1 {
                return Some(Vec::new());
            }
            continue;
        }
        if !valid_css_ident_token(&t) {
            return None;
        }
        match t.as_str() {
            "small-caps" | "all-small-caps" | "petite-caps" | "all-petite-caps"
            | "unicase" | "titling-caps" | "common-ligatures" | "no-common-ligatures"
            | "discretionary-ligatures" | "no-discretionary-ligatures"
            | "historical-ligatures" | "no-historical-ligatures" | "contextual"
            | "no-contextual" | "lining-nums" | "oldstyle-nums" | "proportional-nums"
            | "tabular-nums" | "diagonal-fractions" | "stacked-fractions"
            | "ordinal" | "slashed-zero" | "jis78" | "jis83" | "jis90" | "jis04"
            | "simplified" | "traditional" | "full-width" | "proportional-width"
            | "ruby" => out.push(t),
            _ => return None,
        }
    }
    Some(out)
}

fn parse_counter_list(value: &str, default: i32) -> Option<Vec<(String, i32)>> {
    let v = value.trim();
    if v.eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let tokens = split_value_tokens(v);
    if tokens.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < tokens.len() {
        let name = tokens[i].trim();
        if !valid_css_ident_token(name) {
            return None;
        }
        i += 1;
        let mut val = default;
        if i < tokens.len() {
            if let Ok(n) = tokens[i].trim().parse::<i32>() {
                val = n;
                i += 1;
            }
        }
        out.push((name.to_string(), val));
    }
    Some(out)
}

fn unescape_css_string(inner: &str) -> String {
    let mut out = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        let Some(next) = chars.peek().copied() else {
            break;
        };
        if next == '\n' {
            chars.next();
            continue;
        }
        if next == '\r' {
            chars.next();
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            continue;
        }
        if next.is_ascii_hexdigit() {
            let mut hex = String::new();
            while let Some(&h) = chars.peek() {
                if h.is_ascii_hexdigit() && hex.len() < 6 {
                    hex.push(h);
                    chars.next();
                } else {
                    break;
                }
            }
            if let Some(&ws) = chars.peek() {
                if ws.is_whitespace() {
                    chars.next();
                }
            }
            if let Ok(code) = u32::from_str_radix(&hex, 16) {
                out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
            }
            continue;
        }
        chars.next();
        match next {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            other => out.push(other),
        }
    }
    out
}

fn parse_content_value(
    value: &str,
    style: &ComputedStyle,
    ctx: &ResolveCtx,
) -> Option<Option<String>> {
    let v = value.trim();
    if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("normal") {
        return Some(None);
    }
    let tokens = split_value_tokens_quoted(v);
    if tokens.is_empty() {
        return None;
    }
    let mut out = String::new();
    let mut any = false;
    for tok in tokens {
        let t = tok.trim();
        if t == "/" {
            break;
        }
        if t.len() >= 2
            && ((t.starts_with('"') && t.ends_with('"'))
                || (t.starts_with('\'') && t.ends_with('\'')))
        {
            out.push_str(&unescape_css_string(&t[1..t.len() - 1]));
            any = true;
        } else if t.eq_ignore_ascii_case("open-quote") {
            out.push('\u{201C}');
            any = true;
        } else if t.eq_ignore_ascii_case("close-quote") {
            out.push('\u{201D}');
            any = true;
        } else if t.eq_ignore_ascii_case("no-open-quote")
            || t.eq_ignore_ascii_case("no-close-quote")
        {
            any = true;
        } else if let Some(inner) = strip_balanced_fn(t, "attr") {
            let name = inner.trim();
            if name.is_empty() {
                return None;
            }
            let val = ctx
                .el
                .and_then(|el| attr_lookup(el, name))
                .flatten()
                .unwrap_or("");
            out.push_str(val);
            any = true;
        } else if let Some(inner) = strip_balanced_fn(t, "counter") {
            let name = split_top_level_commas(inner)
                .first()
                .map(|s| s.trim())
                .unwrap_or("");
            if name.is_empty() {
                return None;
            }
            let value = style
                .counter_reset
                .iter()
                .rev()
                .find(|(k, _)| k == name)
                .map(|(_, v)| *v)
                .or_else(|| {
                    style
                        .counter_increment
                        .iter()
                        .rev()
                        .find(|(k, _)| k == name)
                        .map(|(_, v)| *v)
                })
                .unwrap_or(1);
            out.push_str(&value.to_string());
            any = true;
        } else if let Some(inner) = strip_balanced_fn(t, "counters") {
            // `counters(name, sep, style?)` is approximated using the first
            // counter value available (no sibling-counter DOM tracking here).
            let args = split_args(inner);
            if args.len() < 2 || args[0].trim().is_empty() {
                return None;
            }
            let sep = args[1].trim().trim_matches(|c| c == '"' || c == '\'');
            out.push('1');
            out.push_str(sep);
            any = true;
        } else {
            return None;
        }
    }
    if !any {
        return None;
    }
    Some(Some(out))
}

fn rebuild_transitions(style: &mut ComputedStyle) {
    let props = &style.transition_properties;
    if props.is_empty() || props.iter().all(|p| p.eq_ignore_ascii_case("none")) {
        style.transitions.clear();
        return;
    }
    let n = props.len();
    let dur_n = style.transition_durations.len();
    let delay_n = style.transition_delays.len();
    let timing_n = style.transition_timings.len();
    if dur_n == 0 || delay_n == 0 || timing_n == 0 {
        style.transitions.clear();
        return;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(TransitionSpec {
            property: props[i].clone(),
            duration_ms: style.transition_durations[i % dur_n],
            timing: style.transition_timings[i % timing_n],
            delay_ms: style.transition_delays[i % delay_n],
        });
    }
    style.transitions = out;
}

fn parse_transition_property_list(value: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for part in split_top_level_commas(value) {
        let t = part.trim();
        if t.is_empty() {
            return None;
        }
        let lc = t.to_ascii_lowercase();
        if lc == "all" || lc == "none" {
            out.push(lc);
        } else if valid_css_ident_token(t) {
            out.push(t.to_string());
        } else {
            return None;
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_transition_time_list(value: &str, allow_negative: bool) -> Option<Vec<f32>> {
    let mut out = Vec::new();
    for part in split_top_level_commas(value) {
        let t = part.trim();
        if t.is_empty() {
            return None;
        }
        let ms = parse_animation_time_ms(t)?;
        if !allow_negative && ms < 0.0 {
            return None;
        }
        out.push(ms);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_transition_timing_list(value: &str) -> Option<Vec<TimingFunction>> {
    let mut out = Vec::new();
    for part in split_top_level_commas(value) {
        let t = part.trim();
        if t.is_empty() {
            return None;
        }
        out.push(parse_timing_function_token(t)?);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Parse the `transition` shorthand into `(specs, property list)`.
fn parse_transition_shorthand(value: &str) -> Option<Vec<TransitionSpec>> {
    let v = value.trim();
    if v.is_empty() {
        return None;
    }
    let mut specs = Vec::new();
    for part in split_top_level_commas(v) {
        let part = part.trim();
        if part.is_empty() {
            return None;
        }
        let tokens = split_value_tokens(part);
        if tokens.is_empty() {
            return None;
        }
        let mut property: Option<String> = None;
        let mut duration: Option<f32> = None;
        let mut delay: Option<f32> = None;
        let mut timing: Option<TimingFunction> = None;
        let mut none_only = false;
        for tok in tokens {
            let t = tok.trim();
            if t.is_empty() {
                return None;
            }
            if t.eq_ignore_ascii_case("none") {
                none_only = true;
                continue;
            }
            if let Some(ms) = parse_animation_time_ms(t) {
                if duration.is_none() {
                    if ms < 0.0 {
                        return None;
                    }
                    duration = Some(ms);
                } else if delay.is_none() {
                    delay = Some(ms);
                } else {
                    return None;
                }
                continue;
            }
            if let Some(tf) = parse_timing_function_token(t) {
                if timing.is_some() {
                    return None;
                }
                timing = Some(tf);
                continue;
            }
            if property.is_none() && valid_css_ident_token(t) {
                property = Some(t.to_string());
                continue;
            }
            return None;
        }
        if none_only {
            if duration.is_some() || delay.is_some() || timing.is_some() || property.is_some() {
                return None;
            }
            specs.push(TransitionSpec {
                property: "none".to_string(),
                duration_ms: 0.0,
                timing: TimingFunction::Ease,
                delay_ms: 0.0,
            });
            continue;
        }
        specs.push(TransitionSpec {
            property: property.unwrap_or_else(|| "all".to_string()),
            duration_ms: duration.unwrap_or(0.0),
            timing: timing.unwrap_or(TimingFunction::Ease),
            delay_ms: delay.unwrap_or(0.0),
        });
    }
    if specs.is_empty() {
        None
    } else {
        Some(specs)
    }
}

fn apply_property(style: &mut ComputedStyle, prop: &str, raw_value: &str, ctx: &ResolveCtx) {
    if prop.starts_with("--") {
        let name = prop.trim().to_string();
        let val = raw_value.trim().to_string();
        style.custom.retain(|(k, _)| *k != name);
        style.custom.push((name, val));
        return;
    }
    if prop == "color" && raw_value.trim().eq_ignore_ascii_case("currentcolor") {
        // `color: currentColor` is the inherited color, not a previously
        // applied declaration on the same element.
        style.color = ctx.parent.color;
        return;
    }
    if matches!(prop, "stroke" | "fill") && raw_value.trim().eq_ignore_ascii_case("currentcolor") {
        // Resolve against the computed `color` directly to preserve alpha.
        let color = style.color;
        if prop == "stroke" {
            style.stroke = Some(color);
        } else {
            style.fill = Some(color);
        }
        return;
    }
    let expanded = resolve_value(raw_value, style);
    let value = expanded.trim();
    if value.is_empty()
        || contains_var_function(value)
        || contains_env_function(value)
    {
        // Invalid at computed-value time (unresolved/cyclic var): behave like `unset`.
        apply_wide_keyword(style, prop, ctx.parent, WideMode::Unset);
        return;
    }
    let value_lc = value.to_ascii_lowercase();
    let parent = ctx.parent;
    match prop {
        "position" => {
            style.position = match value_lc.as_str() {
                "absolute" => Position::Absolute,
                "fixed" => Position::Fixed,
                "relative" => Position::Relative,
                _ => Position::Static,
            };
        }
        "float" => {
            style.float = match value_lc.as_str() {
                "left" => Float::Left,
                "right" => Float::Right,
                _ => Float::None,
            };
        }
        "clear" => {
            style.clear = match value_lc.as_str() {
                "left" => Clear::Left,
                "right" => Clear::Right,
                "both" | "all" => Clear::Both,
                _ => Clear::None,
            };
        }
        "top" => {
            style.top = if value_lc == "auto" {
                None
            } else {
                parse_length(value)
            };
        }
        "right" => {
            style.right = if value_lc == "auto" {
                None
            } else {
                parse_length(value)
            };
        }
        "bottom" => {
            style.bottom = if value_lc == "auto" {
                None
            } else {
                parse_length(value)
            };
        }
        "left" => {
            style.left = if value_lc == "auto" {
                None
            } else {
                parse_length(value)
            };
        }
        "list-style-type" => {
            if let Some(t) = parse_list_style_type(&value_lc) {
                style.list_style_type = t;
            }
        }
        "list-style-image" => {
            if value_lc == "none" {
                style.list_style_image = None;
            } else if let Some(url) = split_top_level_commas(value)
                .into_iter()
                .find_map(parse_url_function)
            {
                style.list_style_image = Some(url);
            }
        }
        "list-style" => {
            style.list_style_type = ListStyleType::Disc;
            style.list_style_image = None;
            let mut saw_type = false;
            for token in split_value_tokens_quoted(value) {
                let tl = token.trim().to_ascii_lowercase();
                if let Some(url) = parse_url_function(&token) {
                    style.list_style_image = Some(url);
                } else if tl == "none" {
                    if !saw_type {
                        style.list_style_type = ListStyleType::None;
                        saw_type = true;
                    }
                } else if let Some(t) = parse_list_style_type(&tl) {
                    style.list_style_type = t;
                    saw_type = true;
                }
            }
        }
        "display" => {
            style.display = match value_lc.as_str() {
                "none" => Display::None,
                "flex" | "inline-flex" | "-webkit-flex" | "-webkit-box"
                | "-ms-flexbox" | "-ms-inline-flexbox" => Display::Flex,
                "-webkit-inline-box" => Display::InlineBlock,
                "grid" => Display::Grid,
                "inline-grid" => Display::InlineGrid,
                "inline-block" => Display::InlineBlock,
                "inline-table" => Display::InlineTable,
                "table" => Display::Table,
                "table-row" => Display::TableRow,
                "table-cell" => Display::TableCell,
                "table-row-group" => Display::TableRowGroup,
                "table-header-group" => Display::TableHeaderGroup,
                "table-footer-group" => Display::TableFooterGroup,
                "table-caption" => Display::TableCaption,
                "table-column" | "table-column-group" => Display::None,
                "list-item" => Display::ListItem,
                "block" | "flow-root" => Display::Block,
                _ => Display::Inline,
            };
        }
        "vertical-align" => {
            style.vertical_align = match value_lc.as_str() {
                "top" | "text-top" => VerticalAlign::Top,
                "bottom" | "text-bottom" => VerticalAlign::Bottom,
                "baseline" | "sub" | "super" => VerticalAlign::Baseline,
                _ => VerticalAlign::Middle,
            };
        }
        "border-collapse" => {
            style.border_collapse = value_lc == "collapse";
        }
        "border-spacing" => {
            let tokens = split_value_tokens(value);
            let h = tokens
                .first()
                .and_then(|t| parse_length(t))
                .map(|l| ctx.len(&l, style, 0.0))
                .unwrap_or(0.0)
                .max(0.0);
            let v = tokens
                .get(1)
                .and_then(|t| parse_length(t))
                .map(|l| ctx.len(&l, style, 0.0))
                .unwrap_or(h)
                .max(0.0);
            style.border_spacing = Some((h, v));
        }
        "box-sizing" => {
            style.box_sizing_border = value_lc == "border-box";
        }
        "overflow-x" => {
            if let Some(v) = parse_overflow_keyword(value) {
                style.overflow_x = v;
            }
        }
        "overflow-y" => {
            if let Some(v) = parse_overflow_keyword(value) {
                style.overflow_y = v;
            }
        }
        "overflow" => {
            let tokens = split_value_tokens(value);
            match tokens.as_slice() {
                [one] => {
                    if let Some(v) = parse_overflow_keyword(one) {
                        style.overflow_x = v;
                        style.overflow_y = v;
                    }
                }
                [x, y] => {
                    if let (Some(x), Some(y)) =
                        (parse_overflow_keyword(x), parse_overflow_keyword(y))
                    {
                        style.overflow_x = x;
                        style.overflow_y = y;
                    }
                }
                _ => {}
            }
        }
        "color" => {
            if let Some(c) = resolve_color_value(value, style) {
                style.color = c;
            }
        }
        "stroke" | "fill" => {
            let color = if value_lc == "none" {
                Some(Color::TRANSPARENT)
            } else {
                resolve_color_value(value, style)
            };
            if let Some(c) = color {
                if prop == "stroke" {
                    style.stroke = Some(c);
                } else {
                    style.fill = Some(c);
                }
            }
        }
        "stroke-width" => {
            if let Some(w) = parse_stroke_width_value(value, style, ctx) {
                style.stroke_width = Some(w);
            }
        }
        "stroke-dasharray" => {
            if value_lc == "none" {
                style.stroke_dasharray = None;
            } else if let Some(list) = parse_stroke_dasharray_value(value, style, ctx) {
                style.stroke_dasharray = Some(list);
            }
        }
        "stroke-dashoffset" => {
            if let Some(v) = parse_stroke_dashoffset_value(value, style, ctx) {
                style.stroke_dashoffset = v;
            }
        }
        "r" => {
            if let Some(v) = parse_svg_non_negative_length(value, style, ctx) {
                style.r = Some(v);
            }
        }
        "box-shadow" => {
            if value_lc == "none" {
                style.box_shadows.clear();
            } else if let Some(shadows) = parse_box_shadow_list(value, style, ctx) {
                style.box_shadows = shadows;
            }
        }
        "text-shadow" => {
            if value_lc == "none" {
                style.text_shadows.clear();
            } else if let Some(shadows) = parse_text_shadow_list(value, style, ctx) {
                style.text_shadows = shadows;
            }
        }
        "filter" | "-webkit-filter" => {
            if let Some(funcs) = parse_filter_functions(value, style, ctx) {
                let drop = funcs.iter().find_map(|f| match f {
                    FilterFunction::DropShadow(shadow) => Some(*shadow),
                    _ => None,
                });
                style.drop_shadow = drop;
                style.filter_functions = funcs;
            }
        }
        "cursor" => {
            if let Some(kind) = parse_cursor_kind(&value_lc) {
                style.cursor = kind;
            }
        }
        "background-clip" | "-webkit-background-clip" => {
            style.background_clip_text = value_lc.contains("text");
        }
        "-webkit-text-fill-color" => {
            if let Some(c) = resolve_color_value(value, style) {
                style.color = c;
            }
        }
        "background-color" => {
            if value_lc == "transparent" {
                style.background = None;
            } else if let Some(c) = resolve_color_value(value, style) {
                style.background = if c.a == 0 { None } else { Some(c) };
            }
        }
        "background-image" => {
            if let Some(images) = parse_background_image_list(value, style, ctx) {
                apply_background_image_list(style, images);
            }
        }
        "background-size" => {
            if let Some(sizes) = parse_background_size_list(value, style, ctx) {
                apply_background_size_list(style, sizes);
            }
        }
        "background-repeat" => {
            if let Some(repeats) = parse_background_repeat_list(value) {
                apply_background_repeat_list(style, repeats);
            }
        }
        "background-position" => {
            if let Some(positions) = parse_background_position_list(value) {
                apply_background_position_list(style, positions);
            }
        }
        "background" => {
            // The shorthand always resets every background longhand it owns.
            style.background = None;
            style.background_gradient = None;
            style.background_clip_text = false;
            style.background_image_url = None;
            style.background_size = BackgroundSize::Auto;
            style.background_repeat = BackgroundRepeat::Repeat;
            style.background_position = (Length::Px(0.0), Length::Px(0.0));
            style.background_layers.clear();
            style.bg_lists = None;
            if value_lc == "none" || value_lc == "transparent" {
                // already reset
            } else {
                let mut images: Vec<BackgroundImage> = Vec::new();
                let mut sizes: Vec<BackgroundSize> = Vec::new();
                let mut repeats: Vec<BackgroundRepeat> = Vec::new();
                let mut positions: Vec<(Length, Length)> = Vec::new();
                let mut explicit_color: Option<Color> = None;
                for layer_text in split_top_level_commas(value) {
                    if layer_text.trim().is_empty() {
                        continue;
                    }
                    let layer = parse_background_layer(layer_text, style, ctx);
                    let bare_none = layer_text.trim().eq_ignore_ascii_case("none");
                    if !bare_none
                        && layer.url.is_none()
                        && layer.gradient.is_none()
                        && layer.color.is_none()
                        && layer.size.is_none()
                        && layer.repeat.is_none()
                        && layer.position.is_none()
                    {
                        continue;
                    }
                    if let Some(c) = layer.color {
                        explicit_color = Some(c);
                    }
                    let image = if let Some(url) = layer.url {
                        BackgroundImage::Url(url)
                    } else if let Some(gradient) = layer.gradient {
                        BackgroundImage::Gradient(gradient)
                    } else {
                        BackgroundImage::None
                    };
                    images.push(image);
                    sizes.push(layer.size.unwrap_or(BackgroundSize::Auto));
                    repeats.push(layer.repeat.unwrap_or(BackgroundRepeat::Repeat));
                    positions.push(
                        layer
                            .position
                            .unwrap_or((Length::Px(0.0), Length::Px(0.0))),
                    );
                }
                if !images.is_empty() {
                    style.bg_lists = Some(Box::new(BackgroundLists {
                        images: Some(images),
                        sizes: Some(sizes),
                        repeats: Some(repeats),
                        positions: Some(positions),
                    }));
                    rebuild_background_layers(style);
                }
                if let Some(c) = explicit_color {
                    style.background = if c.a == 0 { None } else { Some(c) };
                } else if !style
                    .background_layers
                    .iter()
                    .any(|l| matches!(l.image, BackgroundImage::Url(_)))
                {
                    if let Some(g) = style.background_layers.iter().find_map(|l| {
                        if let BackgroundImage::Gradient(g) = &l.image {
                            Some(g.clone())
                        } else {
                            None
                        }
                    }) {
                        style.background = Some(g.stops[0].color);
                    }
                }
            }
        }
        "font-size" => {
            if let Some(px) = parse_font_size_value(value, parent.font_size, ctx) {
                style.font_size = px.clamp(6.0, 200.0);
            }
        }
        "letter-spacing" => {
            if let Some(sp) = parse_letter_spacing_value(value, style, ctx) {
                style.letter_spacing = sp;
            }
        }
        "font-weight" => match value_lc.as_str() {
            "bold" | "bolder" => style.bold = true,
            "normal" | "lighter" => style.bold = false,
            other => {
                if let Ok(n) = other.parse::<u32>() {
                    style.bold = n >= 600;
                }
            }
        },
        "font-style" => {
            style.italic = matches!(value_lc.as_str(), "italic" | "oblique");
        }
        "font-family" => {
            apply_font_family_value(style, value);
        }
        "font-variant" => {
            if let Some(vars) = parse_font_variant_tokens(value) {
                style.font_variant = vars;
            }
        }
        "font-variant-caps" => {
            let t = value_lc.trim();
            if t == "normal" {
                style.font_variant.clear();
            } else if !t.is_empty() && valid_css_ident_token(t) {
                style.font_variant.retain(|v| {
                    !matches!(
                        v.as_str(),
                        "small-caps"
                            | "all-small-caps"
                            | "petite-caps"
                            | "all-petite-caps"
                            | "unicase"
                            | "titling-caps"
                    )
                });
                style.font_variant.push(t.to_string());
            }
        }
        "font" => {
            let orig_size = style.font_size;
            let orig_bold = style.bold;
            let orig_italic = style.italic;
            let orig_mono = style.mono;
            let orig_family = style.font_family.clone();
            let orig_lh = style.line_height_mult;
            let orig_lh_px = style.line_height_px;
            let orig_variant = style.font_variant.clone();
            let system = match value_lc.trim() {
                "caption" => Some((13.0_f32, None::<&str>)),
                "icon" => Some((16.0, None)),
                "menu" => Some((13.0, None)),
                "message-box" => Some((13.0, None)),
                "small-caption" => Some((11.0, None)),
                "status-bar" => Some((13.0, None)),
                _ => None,
            };
            if let Some((sys_size, fam)) = system {
                style.font_size = sys_size;
                style.bold = false;
                style.italic = false;
                style.mono = false;
                style.font_family = fam.map(str::to_string);
                style.line_height_mult = 1.5;
                style.line_height_px = None;
                style.font_variant.clear();
                return;
            }
            // Shorthand resets every font longhand before applying its parts.
            style.font_size = 16.0;
            style.bold = false;
            style.italic = false;
            style.mono = false;
            style.font_family = None;
            style.line_height_mult = 1.5;
            style.line_height_px = None;
            style.font_variant.clear();
            let tokens = split_value_tokens_quoted(value);
            let mut idx = 0usize;
            let mut size_found = false;
            while idx < tokens.len() {
                let tl = tokens[idx].to_ascii_lowercase();
                match tl.as_str() {
                    "italic" | "oblique" => {
                        style.italic = true;
                        idx += 1;
                        continue;
                    }
                    "bold" | "bolder" => {
                        style.bold = true;
                        idx += 1;
                        continue;
                    }
                    "lighter" => {
                        style.bold = false;
                        idx += 1;
                        continue;
                    }
                    "normal" => {
                        idx += 1;
                        continue;
                    }
                    "small-caps" | "all-small-caps" | "petite-caps" | "all-petite-caps"
                    | "unicase" | "titling-caps" => {
                        style.font_variant.push(tl.clone());
                        idx += 1;
                        continue;
                    }
                    _ => {}
                }
                if let Ok(weight) = tl.parse::<f32>() {
                    if (100.0..=900.0).contains(&weight) {
                        style.bold = weight >= 600.0;
                        idx += 1;
                        continue;
                    }
                }
                let (size_part, lh_part) = match tokens[idx].split_once('/') {
                    Some((a, b)) => (a.to_string(), Some(b.to_string())),
                    None => (tokens[idx].clone(), None),
                };
                if let Some(px) = parse_font_size_value(&size_part, parent.font_size, ctx) {
                    style.font_size = px.clamp(6.0, 200.0);
                    size_found = true;
                    idx += 1;
                    let mut lh = lh_part;
                    if lh.is_none() && idx < tokens.len() && tokens[idx] == "/" {
                        idx += 1;
                        if idx < tokens.len() {
                            lh = Some(tokens[idx].clone());
                            idx += 1;
                        }
                    }
                    if let Some(lh_val) = lh {
                        apply_line_height_value(style, &lh_val, ctx);
                    }
                    break;
                }
                idx += 1;
            }
            if size_found && idx < tokens.len() {
                let family = tokens[idx..].join(" ");
                apply_font_family_value(style, &family);
            } else {
                // An invalid shorthand (including one missing the mandatory
                // family) rolls back every font longhand it touched.
                style.font_size = orig_size;
                style.bold = orig_bold;
                style.italic = orig_italic;
                style.mono = orig_mono;
                style.font_family = orig_family;
                style.line_height_mult = orig_lh;
                style.line_height_px = orig_lh_px;
                style.font_variant = orig_variant;
            }
        }
        "text-align" => {
            style.text_align = match value_lc.as_str() {
                "center" => TextAlign::Center,
                "right" | "end" => TextAlign::Right,
                _ => TextAlign::Left,
            };
        }
        "text-transform" => {
            style.text_transform = match value_lc.as_str() {
                "uppercase" => TextTransform::Uppercase,
                "lowercase" => TextTransform::Lowercase,
                "capitalize" => TextTransform::Capitalize,
                _ => TextTransform::None,
            };
        }
        "text-decoration" | "text-decoration-line" => {
            let none = value_lc.split_whitespace().any(|w| w == "none");
            style.underline = !none && value_lc.contains("underline");
            style.strike = !none && value_lc.contains("line-through");
        }
        "visibility" => match value_lc.as_str() {
            "hidden" | "collapse" => style.visibility_hidden = true,
            "visible" => style.visibility_hidden = false,
            _ => {}
        },
        "pointer-events" => match value_lc.as_str() {
            "auto" => style.pointer_events = PointerEvents::Auto,
            "none" => style.pointer_events = PointerEvents::None,
            _ => {}
        },
        "clip" => {
            // Layout has no general overflow clipping; a fully clipped box
            // (e.g. the visually-hidden `clip: rect(0 0 0 0)` pattern) is
            // hidden via visibility so its text is not painted.
            if clip_rect_is_empty(value, style, ctx) {
                style.visibility_hidden = true;
            }
        }
        "word-break" => {
            style.break_all = value_lc == "break-all";
            style.break_word = value_lc == "break-word";
        }
        "overflow-wrap" | "word-wrap" => {
            if matches!(value_lc.as_str(), "break-word" | "anywhere") {
                style.break_word = true;
            } else if value_lc == "normal" {
                style.break_word = false;
            }
        }
        "aspect-ratio" => {
            let v = value_lc.trim();
            if v == "auto" || v.is_empty() {
                style.aspect_ratio = None;
            } else {
                let v = v.trim_start_matches("auto").trim();
                if let Some((a, b)) = v.split_once('/') {
                    if let (Ok(x), Ok(y)) = (a.trim().parse::<f32>(), b.trim().parse::<f32>()) {
                        if x > 0.0 && y > 0.0 {
                            style.aspect_ratio = Some(x / y);
                        }
                    }
                } else if let Ok(x) = v.parse::<f32>() {
                    if x > 0.0 {
                        style.aspect_ratio = Some(x);
                    }
                }
            }
        }
        "white-space" => {
            let tokens = split_value_tokens(value);
            match tokens.as_slice() {
                [one] => {
                    let v = one.to_ascii_lowercase();
                    match v.as_str() {
                        "normal" => {
                            style.preserve_whitespace = false;
                            style.nowrap = false;
                            style.text_wrap = TextWrap::Wrap;
                        }
                        "nowrap" => {
                            style.preserve_whitespace = false;
                            style.nowrap = true;
                            style.text_wrap = TextWrap::Nowrap;
                        }
                        "pre" => {
                            style.preserve_whitespace = true;
                            style.nowrap = true;
                            style.text_wrap = TextWrap::Nowrap;
                        }
                        "pre-wrap" | "pre-line" | "break-spaces" => {
                            style.preserve_whitespace = true;
                            style.nowrap = false;
                            style.text_wrap = TextWrap::Wrap;
                        }
                        _ => {}
                    }
                }
                [a, b] => {
                    let a = a.to_ascii_lowercase();
                    let b = b.to_ascii_lowercase();
                    let collapse = match a.as_str() {
                        "collapse" => Some(false),
                        "preserve" | "preserve-breaks" | "preserve-spaces" | "break-spaces" => Some(true),
                        _ => None,
                    };
                    let wrap = match b.as_str() {
                        "wrap" => Some(false),
                        "nowrap" => Some(true),
                        _ => None,
                    };
                    if let (Some(pres), Some(nw)) = (collapse, wrap) {
                        style.preserve_whitespace = pres;
                        style.nowrap = nw;
                        style.text_wrap = if nw { TextWrap::Nowrap } else { TextWrap::Wrap };
                    }
                }
                _ => {}
            }
        }
        "line-height" => {
            apply_line_height_value(style, value, ctx);
        }
        "margin" => {
            let tokens = split_value_tokens(value);
            if !tokens.is_empty()
                && tokens.len() <= 4
                && tokens
                    .iter()
                    .all(|t| t.eq_ignore_ascii_case("auto") || parse_length(t).is_some())
            {
                let vals: Vec<(f32, bool)> = tokens
                    .iter()
                    .map(|t| parse_box_token(t, style.font_size, ctx))
                    .collect();
                let pick = |i: usize| vals[i.min(vals.len() - 1)];
                let (t, r, b, l) = match vals.len() {
                    1 => (pick(0), pick(0), pick(0), pick(0)),
                    2 => (pick(0), pick(1), pick(0), pick(1)),
                    3 => (pick(0), pick(1), pick(2), pick(1)),
                    _ => (pick(0), pick(1), pick(2), pick(3)),
                };
                apply_box_margins(style, t, r, b, l);
            }
        }
        "margin-top" | "margin-right" | "margin-bottom" | "margin-left" => {
            let (len, auto) = parse_box_token(value, style.font_size, ctx);
            match prop {
                "margin-top" => style.margin_top = len,
                "margin-right" => {
                    style.margin_right = len;
                    style.margin_right_auto = auto;
                }
                "margin-bottom" => style.margin_bottom = len,
                _ => {
                    style.margin_left = len;
                    style.margin_left_auto = auto;
                }
            }
        }
        "padding" => {
            let tokens = split_value_tokens(value);
            if !tokens.is_empty()
                && tokens.len() <= 4
                && tokens.iter().all(|t| parse_length(t).is_some())
            {
                let vals: Vec<f32> = tokens
                    .iter()
                    .map(|t| parse_box_token(t, style.font_size, ctx).0)
                    .collect();
                let pick = |i: usize| vals[i.min(vals.len() - 1)];
                let (t, r, b, l) = match vals.len() {
                    1 => (pick(0), pick(0), pick(0), pick(0)),
                    2 => (pick(0), pick(1), pick(0), pick(1)),
                    3 => (pick(0), pick(1), pick(2), pick(1)),
                    _ => (pick(0), pick(1), pick(2), pick(3)),
                };
                style.padding_top = t;
                style.padding_right = r;
                style.padding_bottom = b;
                style.padding_left = l;
            }
        }
        "padding-top" | "padding-right" | "padding-bottom" | "padding-left" => {
            let (len, _) = parse_box_token(value, style.font_size, ctx);
            match prop {
                "padding-top" => style.padding_top = len,
                "padding-right" => style.padding_right = len,
                "padding-bottom" => style.padding_bottom = len,
                _ => style.padding_left = len,
            }
        }
        "width" => {
            if value_lc == "auto" {
                style.width = None;
                style.width_keyword = None;
            } else if let Some(kind) = parse_intrinsic_size_keyword(value) {
                style.width = None;
                style.width_keyword = Some(kind);
            } else if let Some(len) = parse_length(value) {
                style.width = Some(len);
                style.width_keyword = None;
            }
        }
        "height" => {
            if value_lc != "auto" {
                if let Some(len) = parse_length(value) {
                    style.height = Some(len);
                }
            } else {
                style.height = None;
            }
        }
        "min-width" => {
            if value_lc == "auto" {
                style.min_width = None;
                style.min_width_keyword = None;
            } else if let Some(kind) = parse_intrinsic_size_keyword(value) {
                style.min_width = None;
                style.min_width_keyword = Some(kind);
            } else if let Some(len) = parse_length(value) {
                style.min_width = Some(len);
                style.min_width_keyword = None;
            }
        }
        "max-width" => {
            if value_lc == "none" {
                style.max_width = None;
                style.max_width_keyword = None;
            } else if let Some(kind) = parse_intrinsic_size_keyword(value) {
                style.max_width = None;
                style.max_width_keyword = Some(kind);
            } else if let Some(len) = parse_length(value) {
                style.max_width = Some(len);
                style.max_width_keyword = None;
            }
        }
        "min-height" => {
            if value_lc == "auto" {
                style.min_height = None;
            } else if let Some(len) = parse_length(value) {
                style.min_height = Some(len);
            }
        }
        "max-height" => {
            if value_lc == "none" {
                style.max_height = None;
            } else if let Some(len) = parse_length(value) {
                style.max_height = Some(len);
            }
        }
        "outline" | "outline-style" | "outline-width" | "outline-offset" | "outline-color" => {
            outline::apply(style, prop, value, ctx);
        }
        "border" | "border-top" | "border-right" | "border-bottom" | "border-left"
        | "border-block" | "border-block-start" | "border-block-end"
        | "border-inline" | "border-inline-start" | "border-inline-end" => {
            let sides = border_shorthand_sides(prop);
            apply_border_shorthand_sides(style, sides, value, ctx);
        }
        "border-top-width" | "border-right-width" | "border-bottom-width"
        | "border-left-width" | "border-block-start-width" | "border-block-end-width"
        | "border-inline-start-width" | "border-inline-end-width"
        | "border-top-style" | "border-right-style" | "border-bottom-style"
        | "border-left-style" | "border-block-start-style" | "border-block-end-style"
        | "border-inline-start-style" | "border-inline-end-style"
        | "border-top-color" | "border-right-color" | "border-bottom-color"
        | "border-left-color" | "border-block-start-color" | "border-block-end-color"
        | "border-inline-start-color" | "border-inline-end-color" => {
            if let Some((side, kind)) = border_longhand_target(prop) {
                match kind {
                    "width" => {
                        if let Some(token) = split_value_tokens(value).first() {
                            if let Some(w) = parse_border_width_token(token, style, ctx) {
                                style.set_border_side_width(side, w);
                            }
                        }
                    }
                    "style" => {
                        if let Some(token) = split_value_tokens(value).first() {
                            if let Some(st) = parse_border_style_token(token) {
                                style.set_border_side_style(side, st);
                            }
                        }
                    }
                    _ => {
                        if let Some(c) = resolve_color_value(value, style) {
                            style.set_border_side_color(side, c);
                        }
                    }
                }
            }
        }
        "border-width" => {
            let tokens = split_value_tokens(value);
            if !tokens.is_empty() && tokens.len() <= 4 {
                let parsed: Option<Vec<f32>> = tokens
                    .iter()
                    .map(|t| parse_border_width_token(t, style, ctx))
                    .collect();
                if let Some([t, r, b, l]) = parsed.as_deref().and_then(expand_four) {
                    style.set_border_side_width(BorderSide::Top, t);
                    style.set_border_side_width(BorderSide::Right, r);
                    style.set_border_side_width(BorderSide::Bottom, b);
                    style.set_border_side_width(BorderSide::Left, l);
                }
            }
        }
        "border-style" => {
            let tokens = split_value_tokens(value);
            if !tokens.is_empty() && tokens.len() <= 4 {
                let parsed: Option<Vec<BorderStyle>> = tokens
                    .iter()
                    .map(|t| parse_border_style_token(t))
                    .collect();
                if let Some([t, r, b, l]) = parsed.as_deref().and_then(expand_four) {
                    style.set_border_side_style(BorderSide::Top, t);
                    style.set_border_side_style(BorderSide::Right, r);
                    style.set_border_side_style(BorderSide::Bottom, b);
                    style.set_border_side_style(BorderSide::Left, l);
                }
            }
        }
        "border-color" => {
            let tokens = split_value_tokens(value);
            if !tokens.is_empty() && tokens.len() <= 4 {
                let parsed: Option<Vec<Color>> = tokens
                    .iter()
                    .map(|t| resolve_color_value(t, style))
                    .collect();
                if let Some([t, r, b, l]) = parsed.as_deref().and_then(expand_four) {
                    style.set_border_side_color(BorderSide::Top, t);
                    style.set_border_side_color(BorderSide::Right, r);
                    style.set_border_side_color(BorderSide::Bottom, b);
                    style.set_border_side_color(BorderSide::Left, l);
                }
            }
        }
        "border-radius" => {
            if let Some(token) = split_value_tokens(value).first() {
                if let Some(len) = parse_length(token) {
                    style.border_radius = Some(len);
                }
            }
        }
        "flex-direction" => {
            if let Some(d) = parse_flex_direction_value(&value_lc) {
                style.flex_direction = d;
            }
        }
        "flex-wrap" => {
            if let Some(w) = parse_flex_wrap_value(&value_lc) {
                style.flex_wrap = w;
            }
        }
        "flex-flow" => {
            if let Some((direction, wrap)) = parse_flex_flow(&value_lc) {
                style.flex_direction = direction;
                style.flex_wrap = wrap;
            }
        }
        "justify-content" => {
            style.justify_content = match value_lc.as_str() {
                "center" => JustifyContent::Center,
                "flex-end" | "end" | "right" => JustifyContent::End,
                "space-between" => JustifyContent::SpaceBetween,
                "space-around" => JustifyContent::SpaceAround,
                "space-evenly" => JustifyContent::SpaceEvenly,
                _ => JustifyContent::Start,
            };
        }
        "align-items" => {
            style.align_items = match value_lc.as_str() {
                "center" => AlignItems::Center,
                "flex-end" | "end" => AlignItems::End,
                "flex-start" | "start" | "baseline" => AlignItems::Start,
                _ => AlignItems::Stretch,
            };
        }
        "align-self" => {
            style.align_self = match value_lc.as_str() {
                "auto" => None,
                "center" => Some(AlignItems::Center),
                "flex-end" | "end" => Some(AlignItems::End),
                "flex-start" | "start" | "baseline" => Some(AlignItems::Start),
                _ => Some(AlignItems::Stretch),
            };
        }
        "gap" => {
            let tokens = split_value_tokens(value);
            if matches!(tokens.len(), 1 | 2) && tokens.iter().all(|t| parse_length(t).is_some()) {
                let row = parse_length(tokens[0])
                    .map(|l| ctx.len(&l, style, ctx.vp.width))
                    .unwrap_or(0.0)
                    .max(0.0);
                let col = tokens
                    .get(1)
                    .and_then(|t| parse_length(t))
                    .map(|l| ctx.len(&l, style, ctx.vp.width))
                    .unwrap_or(row)
                    .max(0.0);
                style.row_gap = row;
                style.column_gap = col;
            }
        }
        "row-gap" => {
            if let Some(l) = parse_length(value) {
                style.row_gap = ctx.len(&l, style, ctx.vp.width).max(0.0);
            }
        }
        "column-gap" => {
            if let Some(l) = parse_length(value) {
                style.column_gap = ctx.len(&l, style, ctx.vp.width).max(0.0);
            }
        }
        "grid-template-columns" => {
            if let Some(t) = parse_grid_template_value(value, style, ctx) {
                style.grid_template_columns = t;
            }
        }
        "grid-template-rows" => {
            if let Some(t) = parse_grid_template_value(value, style, ctx) {
                style.grid_template_rows = t;
            }
        }
        "grid-template-areas" => {
            if let Some(areas) = parse_grid_template_areas(value) {
                style.grid_template_areas = areas;
            }
        }
        "grid-column-start" => {
            if let Some(line) = parse_grid_line(value) {
                style.grid_column_start = line;
            }
        }
        "grid-column-end" => {
            if let Some(line) = parse_grid_line(value) {
                style.grid_column_end = line;
            }
        }
        "grid-row-start" => {
            if let Some(line) = parse_grid_line(value) {
                style.grid_row_start = line;
            }
        }
        "grid-row-end" => {
            if let Some(line) = parse_grid_line(value) {
                style.grid_row_end = line;
            }
        }
        "grid-column" => {
            if let Some((s, e)) = parse_grid_line_shorthand(value) {
                style.grid_column_start = s;
                style.grid_column_end = e;
            }
        }
        "grid-row" => {
            if let Some((s, e)) = parse_grid_line_shorthand(value) {
                style.grid_row_start = s;
                style.grid_row_end = e;
            }
        }
        "grid-area" => {
            if let Some((rs, cs, re, ce)) = parse_grid_area_shorthand(value) {
                style.grid_row_start = rs;
                style.grid_column_start = cs;
                style.grid_row_end = re;
                style.grid_column_end = ce;
            }
        }
        "opacity" => {
            if let Some(v) = parse_opacity_value(value) {
                style.opacity = v;
            }
        }
        "z-index" => {
            let t = value.trim();
            if t.eq_ignore_ascii_case("auto") {
                style.z_index = None;
            } else if let Ok(v) = t.parse::<i32>() {
                style.z_index = Some(v);
            } else if let Some(v) = parse_number(t) {
                if v.is_finite() && v.fract() == 0.0 {
                    style.z_index = Some(v.clamp(i32::MIN as f32, i32::MAX as f32) as i32);
                }
            }
        }
        "transform" | "-webkit-transform" => {
            if let Some((t, ops)) = parse_transform_with_ops(value) {
                style.transform = t;
                style.transform_ops = ops;
            }
        }
        "animation-name" => {
            if let Some(v) = parse_animation_name_list(value) {
                style.anim_names = v;
                rebuild_animations_from_longhands(style);
            }
        }
        "animation-duration" => {
            if let Some(v) = parse_animation_time_list(value, false) {
                style.anim_durations = v;
                rebuild_animations_from_longhands(style);
            }
        }
        "animation-delay" => {
            if let Some(v) = parse_animation_time_list(value, true) {
                style.anim_delays = v;
                rebuild_animations_from_longhands(style);
            }
        }
        "animation-iteration-count" => {
            if let Some(v) = parse_animation_iteration_list(value) {
                style.anim_iterations = v;
                rebuild_animations_from_longhands(style);
            }
        }
        "animation-direction" => {
            if let Some(v) = parse_animation_direction_list(value) {
                style.anim_directions = v;
                rebuild_animations_from_longhands(style);
            }
        }
        "animation-fill-mode" => {
            if let Some(v) = parse_animation_fill_list(value) {
                style.anim_fills = v;
                rebuild_animations_from_longhands(style);
            }
        }
        "animation-timing-function" => {
            if let Some(v) = parse_animation_timing_list(value) {
                style.anim_timings = v;
                rebuild_animations_from_longhands(style);
            }
        }
        "animation" => {
            if let Some(specs) = parse_animation_shorthand(value) {
                set_animation_longhands_from_specs(style, &specs);
            }
        }
        "flex-grow" => {
            if let Some(v) = parse_flex_factor_token(&value_lc) {
                style.flex_grow = v;
            }
        }
        "flex-shrink" => {
            if let Some(v) = parse_flex_factor_token(&value_lc) {
                style.flex_shrink = v;
            }
        }
        "flex-basis" => {
            if let Some(b) = parse_flex_basis_token(&value_lc) {
                style.flex_basis = b;
            }
        }
        "flex" => {
            if let Some((grow, shrink, basis)) = parse_flex_shorthand(value) {
                style.flex_grow = grow;
                style.flex_shrink = shrink;
                style.flex_basis = basis;
            }
        }
        "content" => {
            if let Some(parsed) = parse_content_value(value, style, ctx) {
                style.content = parsed;
            }
        }
        "object-fit" => {
            if let Some(v) = parse_object_fit(value) {
                style.object_fit = v;
            }
        }
        "object-position" => {
            if let Some(pos) = parse_background_position_value(value) {
                style.object_position = pos;
            }
        }
        "transform-origin" => {
            let tokens = split_value_tokens(value);
            if matches!(tokens.len(), 1..=3) {
                let xy_len = tokens.len().min(2);
                let xy = tokens[..xy_len].join(" ");
                if let Some(pos) = parse_background_position_value(&xy) {
                    if tokens.len() == 3 && parse_length(tokens[2]).is_none() {
                        // keep previous invalid
                    } else {
                        style.transform_origin = pos;
                    }
                }
            }
        }
        "transition" | "-webkit-transition" => {
            if let Some(specs) = parse_transition_shorthand(value) {
                style.transition_properties =
                    specs.iter().map(|s| s.property.clone()).collect();
                style.transition_durations = specs.iter().map(|s| s.duration_ms).collect();
                style.transition_delays = specs.iter().map(|s| s.delay_ms).collect();
                style.transition_timings = specs.iter().map(|s| s.timing).collect();
                rebuild_transitions(style);
            }
        }
        "transition-property" | "-webkit-transition-property" => {
            if let Some(list) = parse_transition_property_list(value) {
                style.transition_properties = list;
                rebuild_transitions(style);
            }
        }
        "transition-duration" | "-webkit-transition-duration" => {
            if let Some(list) = parse_transition_time_list(value, false) {
                style.transition_durations = list;
                rebuild_transitions(style);
            }
        }
        "transition-delay" | "-webkit-transition-delay" => {
            if let Some(list) = parse_transition_time_list(value, true) {
                style.transition_delays = list;
                rebuild_transitions(style);
            }
        }
        "transition-timing-function" | "-webkit-transition-timing-function" => {
            if let Some(list) = parse_transition_timing_list(value) {
                style.transition_timings = list;
                rebuild_transitions(style);
            }
        }
        "text-overflow" => {
            if let Some(v) = parse_text_overflow(value) {
                style.text_overflow = v;
            }
        }
        "user-select" | "-webkit-user-select" | "-moz-user-select" | "-ms-user-select" => {
            if let Some(v) = parse_user_select(value) {
                style.user_select = v;
            }
        }
        "appearance" | "-webkit-appearance" | "-moz-appearance" => {
            if let Some(v) = parse_appearance(value) {
                style.appearance = v;
            }
        }
        "touch-action" => {
            if let Some(v) = parse_touch_action(value) {
                style.touch_action = v;
            }
        }
        "will-change" => {
            if let Some(v) = parse_will_change(value) {
                style.will_change = v;
            }
        }
        "text-wrap" => {
            let tokens = split_value_tokens(value);
            if !tokens.is_empty() && tokens.len() <= 2 {
                let mut mode: Option<TextWrap> = None;
                let mut style_part: Option<TextWrap> = None;
                let mut ok = true;
                for tok in &tokens {
                    match tok.trim().to_ascii_lowercase().as_str() {
                        "wrap" => mode = Some(TextWrap::Wrap),
                        "nowrap" => mode = Some(TextWrap::Nowrap),
                        "balance" => style_part = Some(TextWrap::Balance),
                        "pretty" => style_part = Some(TextWrap::Pretty),
                        "stable" => style_part = Some(TextWrap::Stable),
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok && (mode.is_some() || style_part.is_some()) {
                    let final_wrap = style_part.or(mode).unwrap();
                    style.nowrap = final_wrap == TextWrap::Nowrap
                        || (mode == Some(TextWrap::Nowrap) && style_part.is_none());
                    style.text_wrap = final_wrap;
                }
            }
        }
        "align-content" => {
            if matches!(value_lc.as_str(), "normal" | "stretch") {
                style.align_content = None;
            } else if let Some(v) = parse_justify_token(value) {
                style.align_content = Some(v);
            }
        }
        "justify-items" | "justify-self" => {
            if matches!(value_lc.as_str(), "auto" | "legacy" | "normal" | "stretch") {
                if prop == "justify-items" {
                    style.justify_items = None;
                } else {
                    style.justify_self = None;
                }
            } else if let Some(v) = parse_justify_token(value) {
                if prop == "justify-items" {
                    style.justify_items = Some(v);
                } else {
                    style.justify_self = Some(v);
                }
            }
        }
        "place-items" => {
            let tokens = split_value_tokens(value);
            if matches!(tokens.len(), 1 | 2) {
                if let Some(a) = parse_align_items_token(tokens[0]) {
                    if tokens.len() == 1 {
                        style.align_items = a;
                        if let Some(j) = parse_justify_token(tokens[0]) {
                            style.justify_items = Some(j);
                        }
                    } else if let Some(j) = parse_justify_token(tokens[1]) {
                        style.align_items = a;
                        style.justify_items = Some(j);
                    }
                }
            }
        }
        "place-content" => {
            let tokens = split_value_tokens(value);
            if matches!(tokens.len(), 1 | 2) {
                if let Some(a) = parse_justify_token(tokens[0]) {
                    if tokens.len() == 1 {
                        style.align_content = Some(a);
                        style.justify_content = a;
                    } else if let Some(j) = parse_justify_token(tokens[1]) {
                        style.align_content = Some(a);
                        style.justify_content = j;
                    }
                }
            }
        }
        "place-self" => {
            let tokens = split_value_tokens(value);
            if matches!(tokens.len(), 1 | 2) {
                if let Some(a) = parse_align_self_token(tokens[0]) {
                    if tokens.len() == 1 {
                        style.align_self = Some(a);
                        if let Some(j) = parse_justify_token(tokens[0]) {
                            style.justify_self = Some(j);
                        }
                    } else if let Some(j) = parse_justify_token(tokens[1]) {
                        style.align_self = Some(a);
                        style.justify_self = Some(j);
                    }
                }
            }
        }
        "counter-reset" => {
            if let Some(v) = parse_counter_list(value, 0) {
                style.counter_reset = v;
            }
        }
        "counter-increment" => {
            if let Some(v) = parse_counter_list(value, 1) {
                style.counter_increment = v;
            }
        }
        "counter-set" => {
            if let Some(v) = parse_counter_list(value, 0) {
                style.counter_set = v;
            }
        }
        "text-size-adjust" | "-webkit-text-size-adjust" => {
            if let Some(v) = parse_text_size_adjust(value) {
                style.text_size_adjust = v;
            }
        }
        "line-clamp" | "-webkit-line-clamp" => {
            if let Some(v) = parse_line_clamp(value) {
                style.line_clamp = v;
            }
        }
        "margin-inline-start" | "margin-inline-end" | "margin-block-start"
        | "margin-block-end" => {
            let v = value.trim();
            if v.eq_ignore_ascii_case("auto") || parse_length(v).is_some() {
                let (len, auto) = parse_box_token(value, style.font_size, ctx);
                match prop {
                    "margin-inline-start" => {
                        style.margin_left = len;
                        style.margin_left_auto = auto;
                    }
                    "margin-inline-end" => {
                        style.margin_right = len;
                        style.margin_right_auto = auto;
                    }
                    "margin-block-start" => style.margin_top = len,
                    _ => style.margin_bottom = len,
                }
            }
        }
        "margin-inline" | "margin-block" => {
            let tokens = split_value_tokens(value);
            if matches!(tokens.len(), 1 | 2)
                && tokens
                    .iter()
                    .all(|t| t.eq_ignore_ascii_case("auto") || parse_length(t).is_some())
            {
                let vals: Vec<(f32, bool)> = tokens
                    .iter()
                    .map(|t| parse_box_token(t, style.font_size, ctx))
                    .collect();
                let (a, b) = if vals.len() == 1 {
                    (vals[0], vals[0])
                } else {
                    (vals[0], vals[1])
                };
                if prop == "margin-inline" {
                    style.margin_left = a.0;
                    style.margin_left_auto = a.1;
                    style.margin_right = b.0;
                    style.margin_right_auto = b.1;
                } else {
                    style.margin_top = a.0;
                    style.margin_bottom = b.0;
                }
            }
        }
        "padding-inline-start" | "padding-inline-end" | "padding-block-start"
        | "padding-block-end" => {
            if parse_length(value).is_some() {
                let (len, _) = parse_box_token(value, style.font_size, ctx);
                match prop {
                    "padding-inline-start" => style.padding_left = len,
                    "padding-inline-end" => style.padding_right = len,
                    "padding-block-start" => style.padding_top = len,
                    _ => style.padding_bottom = len,
                }
            }
        }
        "padding-inline" | "padding-block" => {
            let tokens = split_value_tokens(value);
            if matches!(tokens.len(), 1 | 2) && tokens.iter().all(|t| parse_length(t).is_some())
            {
                let vals: Vec<f32> = tokens
                    .iter()
                    .map(|t| parse_box_token(t, style.font_size, ctx).0)
                    .collect();
                let (a, b) = if vals.len() == 1 {
                    (vals[0], vals[0])
                } else {
                    (vals[0], vals[1])
                };
                if prop == "padding-inline" {
                    style.padding_left = a;
                    style.padding_right = b;
                } else {
                    style.padding_top = a;
                    style.padding_bottom = b;
                }
            }
        }
        "inset" => {
            let tokens = split_value_tokens(value);
            if (1..=4).contains(&tokens.len()) {
                let mut vals: Vec<Option<Length>> = Vec::new();
                let mut ok = true;
                for t in &tokens {
                    let tt = t.trim();
                    if tt.eq_ignore_ascii_case("auto") {
                        vals.push(None);
                    } else if let Some(len) = parse_length(tt) {
                        vals.push(Some(len));
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    let n = vals.len();
                    let get = |i: usize| vals[i.min(n - 1)].clone();
                    let (t, r, b, l) = match n {
                        1 => (get(0), get(0), get(0), get(0)),
                        2 => (get(0), get(1), get(0), get(1)),
                        3 => (get(0), get(1), get(2), get(1)),
                        _ => (get(0), get(1), get(2), get(3)),
                    };
                    style.top = t;
                    style.right = r;
                    style.bottom = b;
                    style.left = l;
                }
            }
        }
        "inset-inline-start" | "inset-inline-end" | "inset-block-start"
        | "inset-block-end" => {
            let t = value.trim();
            let parsed = if t.eq_ignore_ascii_case("auto") {
                Some(None)
            } else {
                parse_length(t).map(Some)
            };
            if let Some(len) = parsed {
                match prop {
                    "inset-inline-start" => style.left = len,
                    "inset-inline-end" => style.right = len,
                    "inset-block-start" => style.top = len,
                    _ => style.bottom = len,
                }
            }
        }
        "inset-inline" | "inset-block" => {
            let tokens = split_value_tokens(value);
            if matches!(tokens.len(), 1 | 2) {
                let mut vals = Vec::new();
                let mut ok = true;
                for t in &tokens {
                    let tt = t.trim();
                    if tt.eq_ignore_ascii_case("auto") {
                        vals.push(None);
                    } else if let Some(len) = parse_length(tt) {
                        vals.push(Some(len));
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    let (a, b) = if vals.len() == 1 {
                        (vals[0].clone(), vals[0].clone())
                    } else {
                        (vals[0].clone(), vals[1].clone())
                    };
                    if prop == "inset-inline" {
                        style.left = a;
                        style.right = b;
                    } else {
                        style.top = a;
                        style.bottom = b;
                    }
                }
            }
        }
        _ => {}
    }
}

fn parse_box_token(value: &str, font_size: f32, ctx: &ResolveCtx) -> (f32, bool) {
    let v = value.trim();
    if v.eq_ignore_ascii_case("auto") {
        return (0.0, true);
    }
    match parse_length(v) {
        Some(Length::Percent(p)) => (p / 100.0 * ctx.vp.width, false),
        None => (0.0, false),
        Some(len) => (
            resolve_length(&len, font_size, ctx.root_font_size, 0.0, ctx.vp),
            false,
        ),
    }
}

fn apply_box_margins(
    style: &mut ComputedStyle,
    t: (f32, bool),
    r: (f32, bool),
    b: (f32, bool),
    l: (f32, bool),
) {
    style.margin_top = t.0;
    style.margin_right = r.0;
    style.margin_right_auto = r.1;
    style.margin_bottom = b.0;
    style.margin_left = l.0;
    style.margin_left_auto = l.1;
}

fn html_color_attr(value: &str) -> Option<String> {
    let v = value.trim();
    if v.is_empty() {
        return None;
    }
    let candidate = if !v.starts_with('#')
        && matches!(v.len(), 3 | 6)
        && v.chars().all(|c| c.is_ascii_hexdigit())
    {
        format!("#{v}")
    } else {
        v.to_string()
    };
    if parse_color(&candidate).is_some() {
        Some(candidate)
    } else {
        None
    }
}

fn html_length_attr(value: &str) -> Option<String> {
    let v = value.trim().to_ascii_lowercase();
    if v.is_empty() {
        return None;
    }
    if let Some(pct) = v.strip_suffix('%') {
        let n = pct.trim().parse::<f32>().ok()?;
        if n >= 0.0 {
            return Some(format!("{n}%"));
        }
        return None;
    }
    let num = v.strip_suffix("px").unwrap_or(&v).trim();
    let n = num.parse::<f32>().ok()?;
    if n >= 0.0 {
        Some(format!("{n}px"))
    } else {
        None
    }
}

fn html_font_size(value: &str) -> Option<String> {
    let v = value.trim();
    if v.is_empty() {
        return None;
    }
    if let Some(rest) = v.strip_prefix('+').or_else(|| v.strip_prefix('-')) {
        let sign = if v.starts_with('-') { -1.0 } else { 1.0 };
        let n: i32 = rest.trim().parse().ok()?;
        let factor = 1.2_f32.powf(sign * n as f32);
        return Some(format!("{factor:.4}em"));
    }
    let n: i32 = v.parse().ok()?;
    let px = match n {
        i32::MIN..=1 => 10.0,
        2 => 13.0,
        3 => 16.0,
        4 => 18.0,
        5 => 24.0,
        6 => 32.0,
        _ => 48.0,
    };
    Some(format!("{px}px"))
}

/// HTML presentational attributes (the legacy `bgcolor`, `align`, `width`, ... hints).
/// They sit between the UA stylesheet and author rules in the cascade.
fn presentational_hints(el: &Element) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = Vec::new();
    let name = el.name.as_str();
    let attr = |n: &str| el.attr(n);

    if el.attrs.iter().any(|(k, _)| k.eq_ignore_ascii_case("hidden")) {
        let until_found = attr("hidden")
            .map(|v| v.eq_ignore_ascii_case("until-found"))
            .unwrap_or(false);
        if !until_found {
            out.push(("display", "none".to_string()));
        }
    }

    if matches!(
        name,
        "body" | "table" | "tr" | "td" | "th" | "thead" | "tbody" | "tfoot" | "caption"
    ) {
        if let Some(color) = attr("bgcolor").and_then(html_color_attr) {
            out.push(("background-color", color));
        }
        if name == "body" {
            if let Some(color) = attr("text").and_then(html_color_attr) {
                out.push(("color", color));
            }
        }
    }

    if let Some(align) = attr("align") {
        let a = align.trim().to_ascii_lowercase();
        match name {
            "table" => match a.as_str() {
                "center" => {
                    out.push(("margin-left", "auto".to_string()));
                    out.push(("margin-right", "auto".to_string()));
                }
                "right" => out.push(("margin-left", "auto".to_string())),
                _ => {}
            },
            "img" => match a.as_str() {
                "center" => {
                    out.push(("display", "block".to_string()));
                    out.push(("margin-left", "auto".to_string()));
                    out.push(("margin-right", "auto".to_string()));
                }
                // Legacy image alignment floats the image so text wraps beside it.
                "left" => out.push(("float", "left".to_string())),
                "right" => out.push(("float", "right".to_string())),
                _ => {}
            },
            "td" | "th" | "tr" | "thead" | "tbody" | "tfoot" | "caption" | "div" | "p"
            | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "center" | "blockquote" | "ul"
            | "ol" | "li" | "hr" | "legend" | "form" | "section" | "article" | "header"
            | "footer" | "nav" | "main" | "aside" | "figure" | "figcaption" | "dl" | "dt"
            | "dd" | "address" => {
                let ta = match a.as_str() {
                    "center" | "middle" => "center",
                    "right" => "right",
                    "justify" => "justify",
                    "left" => "left",
                    _ => "",
                };
                if !ta.is_empty() {
                    out.push(("text-align", ta.to_string()));
                }
            }
            _ => {}
        }
    }

    if let Some(valign) = attr("valign") {
        if matches!(
            name,
            "td" | "th" | "tr" | "thead" | "tbody" | "tfoot" | "caption" | "table"
        ) {
            let va = match valign.trim().to_ascii_lowercase().as_str() {
                "top" => "top",
                "middle" | "center" => "middle",
                "bottom" => "bottom",
                "baseline" => "baseline",
                _ => "",
            };
            if !va.is_empty() {
                out.push(("vertical-align", va.to_string()));
            }
        }
    }

    if matches!(name, "img" | "table" | "td" | "th") {
        if let Some(w) = attr("width").and_then(html_length_attr) {
            out.push(("width", w));
        }
        if let Some(h) = attr("height").and_then(html_length_attr) {
            out.push(("height", h));
        }
    }

    if matches!(name, "td" | "th")
        && el.attrs.iter().any(|(k, _)| k.eq_ignore_ascii_case("nowrap"))
    {
        out.push(("white-space", "nowrap".to_string()));
    }

    if name == "br" {
        if let Some(clear) = attr("clear") {
            let c = match clear.trim().to_ascii_lowercase().as_str() {
                "left" => "left",
                "right" => "right",
                "all" | "both" => "both",
                _ => "",
            };
            if !c.is_empty() {
                out.push(("clear", c.to_string()));
            }
        }
    }

    if name == "font" {
        if let Some(color) = attr("color").and_then(html_color_attr) {
            out.push(("color", color));
        }
        if let Some(face) = attr("face") {
            let face = face.trim();
            if !face.is_empty() {
                out.push(("font-family", face.to_string()));
            }
        }
        if let Some(size) = attr("size").and_then(html_font_size) {
            out.push(("font-size", size));
        }
    }

    out
}

/// Build global cascade-layer ranks (ascending normal priority) across all
/// stylesheets, honoring nested sublayer order (`a` contains `a.b`).
fn global_layer_ranks(sheets: &[StyleSheet]) -> (std::collections::HashMap<String, u32>, u32) {
    let mut names: Vec<String> = Vec::new();
    for sheet in sheets {
        for name in &sheet.layers {
            if !names.iter().any(|n| n == name) {
                names.push(name.clone());
            }
        }
    }
    let pos = |n: &str| names.iter().position(|x| x == n).unwrap_or(usize::MAX);
    let mut sorted = names.clone();
    sorted.sort_by(|a, b| {
        let sa: Vec<&str> = a.split('.').collect();
        let sb: Vec<&str> = b.split('.').collect();
        let min_len = sa.len().min(sb.len());
        let mut k = 0usize;
        while k < min_len && sa[k] == sb[k] {
            k += 1;
        }
        if k == min_len {
            // Descendant sublayers sort before their parent layer.
            return sb.len().cmp(&sa.len());
        }
        let pa = sa[..=k].join(".");
        let pb = sb[..=k].join(".");
        pos(&pa).cmp(&pos(&pb))
    });
    let mut map = std::collections::HashMap::new();
    for (i, name) in sorted.into_iter().enumerate() {
        map.insert(name, i as u32);
    }
    let count = map.len() as u32;
    (map, count)
}

/// Cascade layer priority key (sorts later = higher priority). Unlayered
/// normal declarations win over layered ones; for `!important` the layer
/// order reverses and unlayered important declarations lose.
fn layer_priority_key(important: bool, layer_rank: Option<u32>, layer_count: u32) -> u32 {
    match layer_rank {
        Some(rank) if important => layer_count.saturating_sub(rank),
        Some(rank) => rank,
        None if important => 0,
        None => layer_count,
    }
}

pub fn compute_style(
    el: &Element,
    parent: &ComputedStyle,
    sheets: &[StyleSheet],
    root_font_size: f32,
    vp: Viewport,
    ancestors: &[&Element],
) -> ComputedStyle {
    let mut style = ComputedStyle::inherit_from(parent, el);
    if el.attr("data-foren-disclosure").is_some() {
        style.display = Display::ListItem;
        style.cursor = CursorKind::Pointer;
    }
    if el.name == "dialog" && !attr_present(el, "open") {
        style.display = Display::None;
    }
    let ctx = ResolveCtx {
        parent,
        root_font_size,
        vp,
        el: Some(el),
    };

    // Each entry: (important, tier, layer rank, specificity, order, prop, value)
    // tier 0 = UA, 1 = author, 2 = inline. Sorting by
    // (cascade rank, layer priority, specificity, order) implements the
    // cascade: !important beats normal regardless of origin/specificity,
    // inline beats author on ties, author beats UA, and cascade layers order
    // author declarations (reversed for !important).
    let (layer_ranks, layer_count) = global_layer_ranks(sheets);
    let mut decls: Vec<(bool, u8, Option<u32>, Specificity, usize, String, String)> = Vec::new();
    let mut ua_order = 0usize;
    for (prop, value) in ua_style(&el.name) {
        decls.push((false, 0, None, Specificity::default(), ua_order, prop.to_string(), value.to_string()));
        ua_order += 1;
    }
    for (prop, value) in ua_form_style(el) {
        decls.push((false, 0, None, Specificity::default(), ua_order, prop.to_string(), value.to_string()));
        ua_order += 1;
    }
    for (prop, value) in presentational_hints(el) {
        decls.push((false, 0, None, Specificity::default(), ua_order, prop.to_string(), value.to_string()));
        ua_order += 1;
    }
    let mut matched: Vec<(&Rule, Specificity, Option<u32>)> = Vec::new();
    for sheet in sheets {
        for rule in &sheet.rules {
            if rule.selector.matches(el, ancestors) {
                let rank = rule
                    .layer
                    .and_then(|i| sheet.layers.get(i))
                    .and_then(|name| layer_ranks.get(name).copied());
                matched.push((rule, rule.specificity, rank));
            }
        }
    }
    // Rule::order restarts in each sheet. Matches already follow document order.
    for (order, (rule, spec, rank)) in matched.into_iter().enumerate() {
        for (prop, value, important) in &rule.declarations {
            decls.push((*important, 1, rank, spec, order, prop.clone(), value.clone()));
        }
    }
    let mut inline_order = 0usize;
    if let Some(inline) = el.attr("style") {
        for (prop, value, important) in parse_declarations(inline) {
            decls.push((important, 2, None, Specificity::default(), inline_order, prop, value));
            inline_order += 1;
        }
    }
    // Cascade order: UA normal < presentational hints < author normal <
    // inline normal < author important < inline important < UA important.
    fn cascade_rank(important: bool, tier: u8) -> u8 {
        if important {
            match tier {
                1 => 3,
                2 => 4,
                _ => 5,
            }
        } else {
            match tier {
                0 => 0,
                1 => 1,
                _ => 2,
            }
        }
    }
    decls.sort_by(|a, b| {
        let ka = (
            cascade_rank(a.0, a.1),
            layer_priority_key(a.0, a.2, layer_count),
            a.3,
            a.4,
        );
        let kb = (
            cascade_rank(b.0, b.1),
            layer_priority_key(b.0, b.2, layer_count),
            b.3,
            b.4,
        );
        ka.cmp(&kb)
    });

    // Custom properties first, so `var()` works regardless of declaration order.
    for (_, _, _, _, _, prop, value) in &decls {
        if prop.starts_with("--") {
            let lv = value.trim().to_ascii_lowercase();
            style.custom.retain(|(k, _)| k != prop);
            if lv == "initial" {
                // resets to guaranteed-invalid (absent)
            } else if matches!(lv.as_str(), "inherit" | "unset" | "revert" | "revert-layer") {
                if let Some((_, pv)) = parent.custom.iter().rev().find(|(k, _)| k == prop) {
                    style.custom.push((prop.clone(), pv.clone()));
                }
            } else {
                style.custom.push((prop.clone(), value.clone()));
            }
        }
    }
    // Pass 1: resolve the final `color` and font-size before other properties
    // so `currentColor`, `em`, `rem` and percentage bases are correct regardless
    // of declaration order.
    for (_, _, _, _, _, prop, value) in &decls {
        if !prop.starts_with("--")
            && (prop == "color" || prop == "font-size" || prop == "font")
        {
            apply_declaration(&mut style, prop, value, &ctx);
        }
    }
    // Pass 2: apply every declaration in cascade order.
    for (_, _, _, _, _, prop, value) in &decls {
        if !prop.starts_with("--") {
            apply_declaration(&mut style, prop, value, &ctx);
        }
    }
    if let Some(px) = style.line_height_px {
        if style.font_size > 0.0 {
            style.line_height_mult = px / style.font_size;
        }
    }

    if el.attr("data-foren-collapsed").is_some() {
        style.display = Display::None;
    } else if style.display == Display::ListItem && style.list_style_type != ListStyleType::None
        && el.attr("data-foren-disclosure").is_some()
    {
        // Reserve a slot inside the summary border for the disclosure marker.
        style.padding_left += style.font_size;
    }
    style
}

pub fn compute_pseudo_style(
    owner: &Element,
    owner_style: &ComputedStyle,
    sheets: &[StyleSheet],
    root_font_size: f32,
    vp: Viewport,
    ancestors_of_owner: &[&Element],
    pseudo: Pseudo,
) -> Option<ComputedStyle> {
    let synth = Element {
        name: "span".to_string(),
        attrs: Vec::new(),
        children: Vec::new(),
    };
    let mut style = ComputedStyle::inherit_from(owner_style, &synth);
    let ctx = ResolveCtx {
        parent: owner_style,
        root_font_size,
        vp,
        el: Some(owner),
    };
    let (layer_ranks, layer_count) = global_layer_ranks(sheets);
    let mut matched: Vec<(&Rule, Specificity, Option<u32>)> = Vec::new();
    for sheet in sheets {
        for rule in &sheet.rules {
            if rule.selector.matches_pseudo(owner, ancestors_of_owner, pseudo) {
                let rank = rule
                    .layer
                    .and_then(|i| sheet.layers.get(i))
                    .and_then(|name| layer_ranks.get(name).copied());
                matched.push((rule, rule.specificity, rank));
            }
        }
    }
    let mut decls: Vec<(bool, Option<u32>, Specificity, usize, String, String)> = Vec::new();
    for (order, (rule, spec, rank)) in matched.into_iter().enumerate() {
        for (prop, value, important) in &rule.declarations {
            decls.push((*important, rank, spec, order, prop.clone(), value.clone()));
        }
    }
    decls.sort_by(|a, b| {
        (
            a.0,
            layer_priority_key(a.0, a.1, layer_count),
            a.2,
            a.3,
        )
            .cmp(&(
                b.0,
                layer_priority_key(b.0, b.1, layer_count),
                b.2,
                b.3,
            ))
    });
    for (_, _, _, _, prop, value) in &decls {
        if prop.starts_with("--") {
            let lv = value.trim().to_ascii_lowercase();
            style.custom.retain(|(k, _)| k != prop);
            if lv == "initial" {
                // absent
            } else if matches!(lv.as_str(), "inherit" | "unset" | "revert" | "revert-layer") {
                if let Some((_, pv)) = owner_style.custom.iter().rev().find(|(k, _)| k == prop) {
                    style.custom.push((prop.clone(), pv.clone()));
                }
            } else {
                style.custom.push((prop.clone(), value.clone()));
            }
        }
    }
    for (_, _, _, _, prop, value) in &decls {
        if !prop.starts_with("--")
            && (prop == "color" || prop == "font-size" || prop == "font")
        {
            apply_declaration(&mut style, prop, value, &ctx);
        }
    }
    for (_, _, _, _, prop, value) in &decls {
        if !prop.starts_with("--") {
            apply_declaration(&mut style, prop, value, &ctx);
        }
    }
    if let Some(px) = style.line_height_px {
        if style.font_size > 0.0 {
            style.line_height_mult = px / style.font_size;
        }
    }
    if style.content.is_none() {
        return None;
    }
    Some(style)
}

pub fn collect_stylesheets(doc: &Element) -> Vec<StyleSheet> {
    collect_stylesheets_with_viewport(
        doc,
        Viewport {
            width: 1280.0,
            height: 800.0,
        },
    )
}

pub fn collect_stylesheets_with_viewport(doc: &Element, vp: Viewport) -> Vec<StyleSheet> {
    let mut styles = DocumentStyles::default();
    styles.for_viewport(doc, vp);
    styles.parsed
}

/// Styles belong to one navigation. Fetched text stays out of HTML snapshots,
/// and each layout follows the current DOM order and media conditions.
#[derive(Default)]
pub struct DocumentStyles {
    linked: std::collections::HashMap<String, Arc<str>>,
    active: Vec<Arc<str>>,
    parsed: Vec<StyleSheet>,
    interaction: InteractionRules,
    viewport: Option<(f32, f32)>,
}

impl DocumentStyles {
    pub fn new(links: impl IntoIterator<Item = (String, String)>) -> Self {
        Self {
            linked: links.into_iter().map(|(href, css)| (href, css.into())).collect(),
            ..Self::default()
        }
    }

    /// Whether a pointer change can affect the current cascade.
    pub fn uses_hover(&self) -> bool {
        self.interaction.hover
    }

    /// The cache only depends on the states referenced by active rules.
    /// For instance, moving focus on a page using just :hover costs no reflow.
    pub fn relevant_state(
        &self,
        state: crate::interaction::InteractionState,
    ) -> crate::interaction::InteractionState {
        let rules = &self.interaction;
        crate::interaction::InteractionState {
            hovered: state.hovered.filter(|_| rules.hover),
            active: state.active.filter(|_| rules.active),
            focused: state.focused.filter(|_| rules.focus || rules.focus_visible),
            pointer_focus: rules.focus_visible && state.focused.is_some() && state.pointer_focus,
            target: state.target.filter(|_| rules.target),
        }
    }

    pub fn for_viewport(&mut self, doc: &Element, vp: Viewport) -> &[StyleSheet] {
        let mut changed = false;
        let size = (vp.width, vp.height);
        let same_size = self.viewport == Some(size);
        let mut count = 0;
        let mut stack = vec![doc];
        while let Some(el) = stack.pop() {
            stack.extend(el.children.iter().rev().filter_map(|n| match n {
                Node::Element(child) => Some(child),
                Node::Text(_) => None,
            }));
            if !matches!(el.name.as_str(), "style" | "link") {
                continue;
            }
            if let Some(media) = el.attr("media") {
                if !media.trim().is_empty() && !media_query_matches(media, vp) {
                    continue;
                }
            }

            let text: Arc<str> = if el.name == "style" {
                el.text_content().into()
            } else {
                let Some(css) = stylesheet_href(el).and_then(|href| self.linked.get(href)) else {
                    continue;
                };
                css.clone()
            };
            if text.trim().is_empty() {
                continue;
            }
            // Media queries inside a sheet depend on the viewport too.
            if count == self.parsed.len() {
                changed = true;
                self.parsed.push(parse_stylesheet_with_viewport(&text, vp));
                self.active.push(text);
            } else if !same_size || self.active[count] != text {
                changed = true;
                self.parsed[count] = parse_stylesheet_with_viewport(&text, vp);
                self.active[count] = text;
            }
            count += 1;
        }
        changed |= self.parsed.len() != count;
        self.parsed.truncate(count);
        self.active.truncate(count);
        if changed {
            let mut interaction = InteractionRules::default();
            for rule in self.parsed.iter().flat_map(|sheet| &sheet.rules) {
                rule.selector.interaction_rules(&mut interaction);
            }
            self.interaction = interaction;
        }
        self.viewport = Some(size);
        &self.parsed
    }
}

pub fn stylesheet_href(link: &Element) -> Option<&str> {
    if link.name != "link" || link.attrs.iter().any(|(name, _)| name == "disabled") {
        return None;
    }
    let mut stylesheet = false;
    for token in link.attr("rel")?.split_ascii_whitespace() {
        if token.eq_ignore_ascii_case("alternate") {
            return None;
        }
        stylesheet |= token.eq_ignore_ascii_case("stylesheet");
    }
    let href = link.attr("href")?.trim();
    (stylesheet && !href.is_empty()).then_some(href)
}

pub fn document_title(doc: &Element) -> Option<String> {
    let title = doc.find("title")?.text_content();
    let collapsed = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        None
    } else {
        Some(collapsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html;

    fn vp() -> Viewport {
        Viewport {
            width: 1000.0,
            height: 800.0,
        }
    }

    #[test]
    fn parses_colors() {
        assert_eq!(parse_color("#fff"), Some(Color::rgb(255, 255, 255)));
        assert_eq!(parse_color("#1a56db"), Some(Color::rgb(0x1a, 0x56, 0xdb)));
        assert_eq!(parse_color("rgb(10, 20, 30)"), Some(Color::rgb(10, 20, 30)));
        assert_eq!(parse_color("rgba(0,0,0,0.5)"), Some(Color::rgba(0, 0, 0, 128)));
        assert_eq!(parse_color("rebeccapurple"), Some(Color::rgb(102, 51, 153)));
        assert_eq!(parse_color("nope"), None);
    }

    #[test]
    fn parses_lengths_and_functions() {
        let v = vp();
        let px = |s: &str| resolve_length(&parse_length(s).unwrap(), 16.0, 16.0, 500.0, v);
        assert_eq!(px("10px"), 10.0);
        assert_eq!(px(".5rem"), 8.0);
        assert_eq!(px("2em"), 32.0);
        assert_eq!(px("50%"), 250.0);
        assert_eq!(px("10vw"), 100.0);
        assert_eq!(px("10vh"), 80.0);
        assert_eq!(px("clamp(1rem, 2.5vw, 1.4rem)"), 22.4);
        assert_eq!(px("min(560px, 90vw)"), 560.0);
        assert_eq!(px("CLAMP(.9rem, 2vw, 1.5rem)"), 20.0);
    }

    #[test]
    fn parses_rules_selectors_and_descendants() {
        let sheet = parse_stylesheet(
            "/* hi */ body { color: #222; } h1, .title { font-size: 32px; margin: 10px 20px; } #hero.card { background: #ff0000; } .clock.secondary .unit { min-width: 10px; } * { box-sizing: border-box; }",
        );
        let tags: Vec<Vec<String>> = sheet
            .rules
            .iter()
            .map(|r| {
                r.selector
                    .parts
                    .iter()
                    .map(|c| format!("{:?}", c.tag))
                    .collect()
            })
            .collect();
        assert_eq!(sheet.rules.len(), 6);
        assert_eq!(tags[0], vec!["Some(\"body\")"]);
        assert_eq!(tags[1], vec!["Some(\"h1\")"]);
        assert_eq!(sheet.rules[2].selector.parts[0].classes, vec!["title"]);
        assert_eq!(sheet.rules[3].selector.parts[0].id.as_deref(), Some("hero"));
        assert_eq!(sheet.rules[3].selector.parts[0].classes, vec!["card"]);
        assert_eq!(sheet.rules[3].specificity, Specificity { ids: 1, classes: 1, tags: 0 });
        assert_eq!(sheet.rules[4].selector.parts.len(), 2);
        assert_eq!(sheet.rules[4].specificity, Specificity { ids: 0, classes: 3, tags: 0 });
        assert!(sheet.rules[5].selector.parts[0].tag.is_none());
    }

    #[test]
    fn descendant_selectors_match_ancestors() {
        let doc = html::parse(
            "<html><body><div class='clock secondary'><div class='unit'><div class='num'>X</div></div></div></body></html>",
        );
        let body = doc.find("body").unwrap();
        let clock = doc.find("div").unwrap();
        let unit = clock.find("div").unwrap();
        let num = unit.find("div").unwrap();
        let sel = Selector::parse(".clock.secondary .num").unwrap();
        assert!(sel.matches(num, &[body, clock, unit]));
        assert!(!sel.matches(unit, &[body, clock]));
    }

    #[test]
    fn computes_cascade_with_specificity_and_inline() {
        let doc = html::parse(
            "<html><head><style>p { color: #111111; font-size: 20px; } .lead { color: #222222; font-size: 1.5em; } #big { font-size: 40px; }</style></head><body><p class=\"lead\" id=\"big\" style=\"margin: 4px\">Hi</p></body></html>",
        );
        let sheets = collect_stylesheets(&doc);
        let p = doc.find("p").unwrap();
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let initial = ComputedStyle::initial();
        let html_style = compute_style(html_el, &initial, &sheets, 16.0, vp(), &[]);
        let body_style = compute_style(body, &html_style, &sheets, 16.0, vp(), &[html_el]);
        let style = compute_style(p, &body_style, &sheets, 16.0, vp(), &[html_el, body]);
        assert_eq!(style.color, Color::rgb(0x22, 0x22, 0x22));
        assert_eq!(style.font_size, 40.0);
        assert_eq!(style.margin_top, 4.0);
        assert_eq!(style.margin_right, 4.0);
        assert_eq!(body_style.margin_top, 8.0);
    }

    #[test]
    fn resolves_inherited_properties_and_ua_defaults() {
        let doc = html::parse("<body><h1>Title <small>sub</small></h1></body>");
        let sheets = collect_stylesheets(&doc);
        let initial = ComputedStyle::initial();
        let body = doc.find("body").unwrap();
        let body_style = compute_style(body, &initial, &sheets, 16.0, vp(), &[]);
        let h1 = doc.find("h1").unwrap();
        let h1_style = compute_style(h1, &body_style, &sheets, 16.0, vp(), &[body]);
        assert_eq!(h1_style.display, Display::Block);
        assert_eq!(h1_style.font_size, 32.0);
        assert!(h1_style.bold);
        let small = h1.find("small").unwrap();
        let small_style = compute_style(small, &h1_style, &sheets, 16.0, vp(), &[body, h1]);
        assert_eq!(small_style.font_size, 32.0 * 0.85);
        assert!(small_style.bold);
    }

    #[test]
    fn parses_flex_and_modern_declarations() {
        let css = "body { margin: 0; min-height: 100vh; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 1.3rem; padding: 1.5rem; box-sizing: border-box; text-transform: uppercase; }\n.clock { display: flex; gap: clamp(.6rem, 2vw, 1.4rem); }\n.unit { flex-direction: column; min-width: clamp(4rem, 14vw, 8rem); padding: clamp(.9rem, 2vw, 1.5rem) clamp(.6rem, 1.5vw, 1.2rem); border: 1px solid #1f2a36; border-radius: 14px; }";
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.rules.len(), 3, "expected all rules parsed");
        let doc = html::parse("<body style='display:flex; flex-direction: column'>x</body>");
        let body = doc.find("body").unwrap();
        let style = compute_style(body, &ComputedStyle::initial(), std::slice::from_ref(&sheet), 16.0, vp(), &[]);
        assert_eq!(style.display, Display::Flex);
        assert_eq!(style.flex_direction, FlexDirection::Column);
        assert_eq!(style.align_items, AlignItems::Center);
        assert_eq!(style.justify_content, JustifyContent::Center);
        assert_eq!(style.row_gap, 20.8);
        assert_eq!(style.padding_top, 24.0);
        assert!(style.box_sizing_border);
        assert_eq!(style.text_transform, TextTransform::Uppercase);
        assert_eq!(style.min_height, Some(Length::Vh(100.0)));
        assert_eq!(style.flex_shrink, 1.0);
    }

    #[test]
    fn resolves_css_custom_properties_and_var() {
        let css = ":root { --bg: #08060d; --magenta: #ff2e97; --chip-c: var(--cyan); --cyan: #00f0ff; } body { background: var(--bg); color: var(--txt, #f3effd); } .tag { color: var(--chip-c); border: 1px solid var(--magenta); }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse("<html><body><span class='tag' style='--chip-c:var(--magenta)'>x</span></body></html>");
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let tag = doc.find("span").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let html_style = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let body_style = compute_style(body, &html_style, sheets, 16.0, vp(), &[html_el]);
        assert_eq!(body_style.background, Some(Color::rgb(0x08, 0x06, 0x0d)));
        assert_eq!(body_style.color, Color::rgb(0xf3, 0xef, 0xfd));
        let tag_style = compute_style(tag, &body_style, sheets, 16.0, vp(), &[html_el, body]);
        assert_eq!(tag_style.color, Color::rgb(0xff, 0x2e, 0x97));
        assert_eq!(tag_style.border_color, Color::rgb(0xff, 0x2e, 0x97));
        assert_eq!(tag_style.border_width, 1.0);
    }

    #[test]
    fn parses_linear_gradients() {
        let g = parse_gradient("linear-gradient(90deg, #ff2e97, #e8ff3d 60%, #00f0ff)").unwrap();
        assert_eq!(g.angle_deg, 90.0);
        assert_eq!(g.stops.len(), 3);
        assert_eq!(g.stops[0].offset, 0.0);
        assert!((g.stops[1].offset - 0.6).abs() < 0.001);
        assert_eq!(g.stops[2].offset, 1.0);
        assert_eq!(g.stops[0].color, Color::rgb(0xff, 0x2e, 0x97));
        let mid = g.sample(0.3);
        assert!(mid.r > 0x80 && mid.g > 0x80);
        let g2 = parse_gradient("linear-gradient(to bottom right, var(--a), var(--b))");
        assert!(g2.is_none());
        let g3 = parse_gradient("linear-gradient(to bottom right, rgba(0,0,0,0.5), #fff)").unwrap();
        assert_eq!(g3.angle_deg, 135.0);
        assert_eq!(g3.stops[0].color.a, 128);
    }

    #[test]
    fn at_rules_do_not_swallow_following_rules() {
        let css = "@keyframes bob { 0%,100% { transform: translateY(0) } 50% { transform: translateY(-10px) } } h1 { font-size: 60px; } @media (max-width: 600px) { h1 { font-size: 30px; } } .after { color: red; } @media (min-width: 900px) { .after { color: blue; } }";
        let wide = parse_stylesheet_with_viewport(css, Viewport { width: 1280.0, height: 800.0 });
        let h1: Vec<_> = wide.rules.iter().filter(|r| r.selector.parts[0].tag.as_deref() == Some("h1")).collect();
        assert_eq!(h1.len(), 1);
        assert_eq!(h1[0].declarations[0].1, "60px");
        let after: Vec<_> = wide.rules.iter().filter(|r| r.selector.parts[0].classes == vec!["after"]).collect();
        assert_eq!(after.len(), 2);
        assert_eq!(after[0].declarations[0].1, "red");
        assert_eq!(after[1].declarations[0].1, "blue");
        let narrow = parse_stylesheet_with_viewport(css, Viewport { width: 500.0, height: 800.0 });
        let h1n: Vec<_> = narrow.rules.iter().filter(|r| r.selector.parts[0].tag.as_deref() == Some("h1")).collect();
        assert_eq!(h1n.len(), 2);
        assert_eq!(h1n[1].declarations[0].1, "30px");
        let after_n: Vec<_> = narrow.rules.iter().filter(|r| r.selector.parts[0].classes == vec!["after"]).collect();
        assert_eq!(after_n.len(), 1);
    }

    #[test]
    fn parses_font_face_rules() {
        let css = "@font-face { font-family: 'Nunito'; font-style: normal; font-weight: 700; src: url(https://example.com/nunito-700.ttf) format('truetype'); } @font-face { font-family: 'Space Mono'; src: url(/fonts/space.woff2) format('woff2'), url(/fonts/space.ttf) format('truetype'); } body { font-family: 'Nunito', sans-serif; }";
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.font_faces.len(), 2);
        assert_eq!(sheet.font_faces[0].family, "Nunito");
        assert_eq!(sheet.font_faces[0].weight, 700);
        assert_eq!(sheet.font_faces[0].url, "https://example.com/nunito-700.ttf");
        assert_eq!(sheet.font_faces[1].family, "Space Mono");
        assert_eq!(sheet.font_faces[1].weight, 400);
        assert_eq!(sheet.font_faces[1].url, "/fonts/space.ttf");
        let doc = html::parse("<body>x</body>");
        let body = doc.find("body").unwrap();
        let style = compute_style(body, &ComputedStyle::initial(), std::slice::from_ref(&sheet), 16.0, vp(), &[]);
        assert_eq!(style.font_family.as_deref(), Some("nunito"));
        assert!(!style.mono);
    }

    #[test]
    fn parses_pseudo_elements_and_content() {
        let css = ".divider { display: flex; align-items: center; gap: 1rem; } .divider::before, .divider::after { content: ''; flex: 1; height: 1px; background: linear-gradient(90deg, transparent, var(--violet), transparent); } .quote::before { content: '“'; } :root { --violet: #8b3dff; }";
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.rules.len(), 5);
        let doc = html::parse("<html><body><div class='divider'>x</div><div class='quote'>hi</div></body></html>");
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let divider = doc.find("div").unwrap();
        let ds = compute_style(divider, &bs, sheets, 16.0, vp(), &[html_el, body]);
        let before = compute_pseudo_style(divider, &ds, sheets, 16.0, vp(), &[html_el, body], Pseudo::Before).unwrap();
        assert_eq!(before.content.as_deref(), Some(""));
        assert_eq!(before.flex_grow, 1.0);
        assert_eq!(before.height, Some(Length::Px(1.0)));
        assert!(before.background_gradient.is_some());
        assert!(compute_pseudo_style(divider, &ds, sheets, 16.0, vp(), &[html_el, body], Pseudo::After).is_some());
        let quote = body.elements().nth(1).unwrap();
        let qs = compute_style(quote, &bs, sheets, 16.0, vp(), &[html_el, body]);
        let qb = compute_pseudo_style(quote, &qs, sheets, 16.0, vp(), &[html_el, body], Pseudo::Before).unwrap();
        assert_eq!(qb.content.as_deref(), Some("“"));
        // Normal selector does not match the pseudo rule
        assert!(!sheet.rules[1].selector.matches(divider, &[html_el, body]));
    }

    #[test]
    fn important_and_tuple_specificity_follow_css_cascade() {
        let css = "\
            .c1.c2.c3.c4.c5.c6.c7.c8.c9.c10.c11 { color: #00ff00; } \
            #hero { color: #0000ff; } \
            #hero { color: #123456; } \
            p { color: #222222 !important; } \
            #hero { color: #333333; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse("<html><body><div id='hero' class='c1 c2 c3 c4 c5 c6 c7 c8 c9 c10 c11'>x</div><p style='color:#111111'>y</p></body></html>");
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let div = doc.find("div").unwrap();
        let p = doc.find("p").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let ds = compute_style(div, &bs, sheets, 16.0, vp(), &[html_el, body]);
        // Any ID beats any number of classes: the later #hero rule (#333333) wins over 11 classes.
        assert_eq!(ds.color, Color::rgb(0x33, 0x33, 0x33));
        let ps = compute_style(p, &bs, sheets, 16.0, vp(), &[html_el, body]);
        // Author !important beats an inline normal declaration.
        assert_eq!(ps.color, Color::rgb(0x22, 0x22, 0x22));
        // Inline !important beats author !important.
        let doc2 = html::parse("<html><body style='margin:0'><p style='color:#abcdef !important'>z</p></body></html>");
        let sheets2 = std::slice::from_ref(&sheet);
        let html2 = doc2.find("html").unwrap();
        let body2 = doc2.find("body").unwrap();
        let p2 = doc2.find("p").unwrap();
        let hs2 = compute_style(html2, &initial, sheets2, 16.0, vp(), &[]);
        let bs2 = compute_style(body2, &hs2, sheets2, 16.0, vp(), &[html2]);
        let ps2 = compute_style(p2, &bs2, sheets2, 16.0, vp(), &[html2, body2]);
        assert_eq!(ps2.color, Color::rgb(0xab, 0xcd, 0xef));
    }

    fn find_id<'a>(root: &'a crate::html::Element, id: &str) -> &'a crate::html::Element {
        let mut stack: Vec<&crate::html::Element> = root.elements().collect();
        while let Some(e) = stack.pop() {
            if e.attr("id") == Some(id) {
                return e;
            }
            stack.extend(e.elements());
        }
        panic!("missing id {id}")
    }

    #[test]
    fn attribute_selector_operators() {
        let doc = html::parse(
            "<html><body><div id='a' class='foo bar' data-x='Hello World' lang='en-US' title='Hi there'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let div = doc.find("div").unwrap();
        let anc = [html_el, body];
        let yes = |s: &str| Selector::parse(s).unwrap_or_else(|| panic!("parse {s}")).matches(div, &anc);
        let no = |s: &str| !Selector::parse(s).unwrap_or_else(|| panic!("parse {s}")).matches(div, &anc);
        assert!(yes("[data-x]"));
        assert!(yes("[data-x='Hello World']"));
        assert!(yes("[data-x='hello world' i]"));
        assert!(yes("[data-x='hello world' I]"));
        assert!(no("[data-x='hello world']"));
        assert!(yes("[class~=bar]"));
        assert!(no("[class~='foo bar']"));
        assert!(yes("[lang|=en]"));
        assert!(no("[lang|=e]"));
        assert!(yes("[data-x^=Hello]"));
        assert!(yes("[data-x$=World]"));
        assert!(yes("[data-x*='lo Wo']"));
        assert!(no("[data-x^='']"));
        assert!(yes("[title='Hi there' s]"));
        assert!(yes("[ data-x = \"Hello World\" ]"));
        assert!(no("[missing]"));
        assert!(no("[data-x=Hello]"));
        assert!(Selector::parse("[data-x=]").is_none());
        assert!(Selector::parse("[data-x='unterminated]").is_none());
    }

    #[test]
    fn combinator_selectors_match_tree() {
        let doc = html::parse(
            "<html><body><div class='a'><p id='p1' class='p1'></p><span id='s1' class='s1'></span>\
             <p id='p2' class='p2'></p><span id='s2' class='s2'></span></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let a = doc.find("div").unwrap();
        let p1 = find_id(body, "p1");
        let s1 = find_id(body, "s1");
        let p2 = find_id(body, "p2");
        let s2 = find_id(body, "s2");
        let in_a = [html_el, body, a];
        let m = |s: &str, el: &crate::html::Element, anc: &[&crate::html::Element]| {
            Selector::parse(s).unwrap_or_else(|| panic!("parse {s}")).matches(el, anc)
        };
        assert!(m(".a > p", p1, &in_a));
        assert!(m(".a > p", p2, &in_a));
        assert!(!m(".a > span", p1, &in_a));
        assert!(m(".a span", s1, &in_a));
        assert!(m("body .s2", s2, &in_a));
        assert!(m(".p1 + .s1", s1, &in_a));
        assert!(!m(".p2 + .s1", s1, &in_a));
        assert!(m(".s1 + .p2", p2, &in_a));
        assert!(m(".p1 ~ .s2", s2, &in_a));
        assert!(!m(".p2 ~ .s1", s1, &in_a));
        assert!(m("body > .a > .s2", s2, &in_a));
        assert!(!m("body > .a > .s1", p1, &in_a));
        assert!(m("html .a .p1", p1, &in_a));
        assert!(!m(".a > .p1 + .s1 + .p2 + .s2 + p", p2, &in_a));
        assert!(Selector::parse("div > > p").is_none());
        assert!(Selector::parse("div >").is_none());
    }

    #[test]
    fn structural_pseudo_classes_and_nth_formulas() {
        let doc = html::parse(
            "<html><body><ul><li id='a'></li><li id='b'></li><li id='c'></li><li id='d'></li></ul>\
             <p id='e'></p><p id='f'></p><div id='g'><span id='h'></span></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let ul = doc.find("ul").unwrap();
        let li = |id: &str| find_id(body, id);
        let li_anc = [html_el, body, ul];
        let m = |s: &str, id: &str, anc: &[&crate::html::Element]| {
            Selector::parse(s).unwrap_or_else(|| panic!("parse {s}")).matches(li(id), anc)
        };
        assert!(m("li:first-child", "a", &li_anc));
        assert!(!m("li:first-child", "b", &li_anc));
        assert!(m("li:last-child", "d", &li_anc));
        assert!(!m("li:last-child", "c", &li_anc));
        assert!(!m("li:only-child", "a", &li_anc));
        assert!(m("li:nth-child(2n+1)", "a", &li_anc));
        assert!(m("li:nth-child(2n+1)", "c", &li_anc));
        assert!(!m("li:nth-child(2n+1)", "b", &li_anc));
        assert!(m("li:nth-child(odd)", "c", &li_anc));
        assert!(m("li:nth-child(even)", "b", &li_anc));
        assert!(m("li:nth-child( 2n + 1 )", "a", &li_anc));
        assert!(m("li:nth-child(-n+3)", "a", &li_anc));
        assert!(m("li:nth-child(-n + 3)", "c", &li_anc));
        assert!(!m("li:nth-child(-n+3)", "d", &li_anc));
        assert!(m("li:nth-child(3)", "c", &li_anc));
        assert!(!m("li:nth-child(3)", "b", &li_anc));
        assert!(m("li:nth-last-child(2)", "c", &li_anc));
        assert!(m("li:nth-last-child(1)", "d", &li_anc));
        assert!(m("li:nth-of-type(2)", "b", &li_anc));
        assert!(m("li:nth-last-of-type(2)", "c", &li_anc));
        let p = |id: &str| find_id(body, id);
        let p_anc = [html_el, body];
        assert!(Selector::parse("p:first-of-type").unwrap().matches(p("e"), &p_anc));
        assert!(Selector::parse("p:last-of-type").unwrap().matches(p("f"), &p_anc));
        assert!(!Selector::parse("p:first-of-type").unwrap().matches(p("f"), &p_anc));
        let span = find_id(body, "h");
        let div = find_id(body, "g");
        let span_anc = [html_el, body, div];
        assert!(Selector::parse("span:only-child").unwrap().matches(span, &span_anc));
        assert!(Selector::parse("span:only-of-type").unwrap().matches(span, &span_anc));
        assert!(Selector::parse("span:nth-of-type(1)").unwrap().matches(span, &span_anc));
    }

    #[test]
    fn root_empty_and_link_form_pseudos() {
        let doc = html::parse(
            "<html><body><div id='e'></div><div id='w'> </div><div id='t'>x</div><div id='c'><span></span></div>\
             <a id='l1' href='x'>a</a><a id='l2'>b</a><area id='l3' href='y'>\
             <input id='c1' checked><input id='c2'><option id='c3' selected></option>\
             <input id='d1' disabled><input id='d2'><input id='r1' required><textarea id='o1'></textarea></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let root = Selector::parse(":root").unwrap();
        assert!(root.matches(html_el, &[]));
        assert!(!root.matches(body, &[html_el]));
        let body_anc = [html_el, body];
        assert!(Selector::parse("div:empty").unwrap().matches(find_id(body, "e"), &body_anc));
        assert!(!Selector::parse("div:empty").unwrap().matches(find_id(body, "w"), &body_anc));
        assert!(!Selector::parse("div:empty").unwrap().matches(find_id(body, "t"), &body_anc));
        assert!(!Selector::parse("div:empty").unwrap().matches(find_id(body, "c"), &body_anc));
        let m = |s: &str, id: &str| {
            Selector::parse(s).unwrap_or_else(|| panic!("parse {s}")).matches(find_id(body, id), &body_anc)
        };
        assert!(m("a:link", "l1"));
        assert!(m("a:any-link", "l1"));
        assert!(!m("a:link", "l2"));
        assert!(m("area:any-link", "l3"));
        assert!(m("input:checked", "c1"));
        assert!(!m("input:checked", "c2"));
        assert!(m("option:checked", "c3"));
        assert!(m("input:disabled", "d1"));
        assert!(!m("input:disabled", "d2"));
        assert!(m("input:enabled", "d2"));
        assert!(!m("input:enabled", "d1"));
        assert!(m("input:required", "r1"));
        assert!(m("input:optional", "d2"));
        assert!(m("textarea:required", "o1") == false);
        assert!(m("textarea:optional", "o1"));
    }

    #[test]
    fn validation_and_range_pseudos() {
        let doc = html::parse(
            "<html><body><form id='f'>             <input id='ok' value='abc'>             <input id='bad' required>             <input id='pat' pattern='[0-9]+' value='abc'>             <input id='patok' pattern='[0-9]+' value='123'>             <input id='email' type='email' value='nope'>             <input id='num' type='number' min='4' max='10' step='2' value='6'>             <input id='numlow' type='number' min='5' max='10' value='2'>             <input id='numhi' type='number' min='5' max='10' value='12'>             <input id='numstep' type='number' min='0' max='10' step='2' value='3'>             <input id='range' type='range' min='0' max='10' value='20'>             <input id='dis' required disabled>             <input id='ro' required readonly>             <select id='sel' required><option value=''>choose</option><option value='a'>A</option></select>             <select id='selok' required><option value='a' selected>A</option></select>             <textarea id='ta' required minlength='3'>ab</textarea>             <input id='rad1' type='radio' name='g' required>             <input id='rad2' type='radio' name='g' checked>             </form></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let form = find_id(body, "f");
        let anc = [html_el, body, form];
        let m = |s: &str, id: &str| {
            Selector::parse(s)
                .unwrap_or_else(|| panic!("parse {s}"))
                .matches(find_id(body, id), &anc)
        };
        assert!(m("input:valid", "ok"));
        assert!(m("input:invalid", "bad"));
        assert!(!m("input:valid", "bad"));
        assert!(m("input:invalid", "pat"));
        assert!(m("input:valid", "patok"));
        assert!(m("input:invalid", "email"));
        assert!(m("input:valid", "num"));
        assert!(m("input:in-range", "num"));
        assert!(!m("input:out-of-range", "num"));
        assert!(m("input:out-of-range", "numlow"));
        assert!(m("input:invalid", "numlow"));
        assert!(!m("input:in-range", "numlow"));
        assert!(m("input:out-of-range", "numhi"));
        assert!(m("input:invalid", "numstep"));
        assert!(m("input:out-of-range", "range"));
        assert!(!m("input:valid", "dis"));
        assert!(!m("input:invalid", "dis"));
        assert!(m("input:required", "dis"));
        assert!(!m("input:valid", "ro"));
        assert!(!m("input:invalid", "ro"));
        assert!(m("select:invalid", "sel"));
        assert!(m("select:valid", "selok"));
        assert!(m("textarea:invalid", "ta"));
        assert!(m("textarea:required", "ta"));
        assert!(m("input:valid", "rad1"));
        assert!(m("input:required", "rad1"));
    }

    #[test]
    fn not_is_where_matching_and_specificity() {
        let doc = html::parse(
            "<html><body><ul><li id='a' class='on'></li><li id='b' class='off'></li><li id='c' class='off x'></li></ul></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let ul = doc.find("ul").unwrap();
        let anc = [html_el, body, ul];
        let m = |s: &str, id: &str| {
            Selector::parse(s).unwrap_or_else(|| panic!("parse {s}")).matches(find_id(body, id), &anc)
        };
        assert!(!m("li:not(.on)", "a"));
        assert!(m("li:not(.on)", "b"));
        assert!(m("li:not(.on, .x)", "b"));
        assert!(!m("li:not(.on, .x)", "c"));
        assert!(m(":is(.on, .x)", "a"));
        assert!(m(":is(.on, .x)", "c"));
        assert!(!m(":is(.on, .x)", "b"));
        assert!(m(":where(.on, #b)", "b"));
        assert!(!m(":where(.on, #b)", "c"));
        assert!(m("li:is(.on, .x)", "a"));
        assert!(m(":not(:is(.on, .x))", "b"));
        assert!(!m(":not(:is(.on, .x))", "a"));
        assert!(m(":is(ul > .on)", "a"));
        assert_eq!(
            Selector::parse(":is(.x, #y)").unwrap().specificity(),
            Specificity { ids: 1, classes: 0, tags: 0 }
        );
        assert_eq!(
            Selector::parse(":where(#id, .c)").unwrap().specificity(),
            Specificity { ids: 0, classes: 0, tags: 0 }
        );
        assert_eq!(
            Selector::parse(":not(.a, #b)").unwrap().specificity(),
            Specificity { ids: 1, classes: 0, tags: 0 }
        );
        assert_eq!(
            Selector::parse("div:is(.a, #b) span").unwrap().specificity(),
            Specificity { ids: 1, classes: 0, tags: 2 }
        );
        assert_eq!(
            Selector::parse("li:nth-child(2n+1)").unwrap().specificity(),
            Specificity { ids: 0, classes: 1, tags: 1 }
        );
        assert_eq!(
            Selector::parse("*").unwrap().specificity(),
            Specificity { ids: 0, classes: 0, tags: 0 }
        );
        assert_eq!(
            Selector::parse(".a[data-x]:hover").unwrap().specificity(),
            Specificity { ids: 0, classes: 3, tags: 0 }
        );
    }

    #[test]
    fn dynamic_pseudo_classes_never_match_but_rule_survives() {
        let doc = html::parse("<html><body><a id='a' class='btn ok' href='#'>x</a><p id='p' class='good'>y</p></body></html>");
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let a = find_id(body, "a");
        let p = find_id(body, "p");
        let anc = [html_el, body];
        for dyn_sel in [
            "a:hover",
            "a:active",
            "a:focus",
            "a:focus-visible",
            "a:visited",
            "a:target",
            "a:-webkit-any-link",
            "a:-moz-any-link",
            "a:unknown-pseudo",
            "a:hover:focus",
        ] {
            let sel = Selector::parse(dyn_sel).unwrap_or_else(|| panic!("parse {dyn_sel}"));
            assert!(!sel.matches(a, &anc), "{dyn_sel} must never match");
        }
        for bad in [
            "a::placeholder",
            "a::selection",
            "a::marker",
            "p::first-line",
            "p:first-line",
            "p:first-letter",
            "div::-webkit-scrollbar",
            "a::-moz-selection",
            "a::before::after",
        ] {
            assert!(Selector::parse(bad).is_none(), "{bad} should be dropped");
        }
        let css = ".ok, a:hover { color: #112233; } .good, a::placeholder { color: #445566; } .never::-moz-selection { color: #ff0000; }";
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.rules.len(), 3, "one selector per valid branch");
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let as_ = compute_style(a, &bs, sheets, 16.0, vp(), &[html_el, body]);
        let ps = compute_style(p, &bs, sheets, 16.0, vp(), &[html_el, body]);
        assert_eq!(as_.color, Color::rgb(0x11, 0x22, 0x33));
        assert_eq!(ps.color, Color::rgb(0x44, 0x55, 0x66));
    }

    #[test]
    fn pseudo_elements_with_complex_selectors_and_specificity() {
        let doc = html::parse(
            "<html><body><div id='main' class='card'><span class='title'>T</span><span class='x'>X</span></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let main = find_id(body, "main");
        let anc = [html_el, body];
        let before = Selector::parse(".card > .title::before").unwrap();
        assert_eq!(before.pseudo, Pseudo::Before);
        assert_eq!(
            before.specificity(),
            Specificity { ids: 0, classes: 2, tags: 1 }
        );
        let title = main
            .elements()
            .find(|e| e.name == "span" && e.attr("class") == Some("title"))
            .unwrap();
        let title_anc = [html_el, body, main];
        assert!(!before.matches(title, &title_anc));
        assert!(before.matches_pseudo(title, &title_anc, Pseudo::Before));
        assert!(!before.matches_pseudo(title, &title_anc, Pseudo::After));

        let mixed = parse_stylesheet(
            "#main .x::before, .card:hover::after, :is(.a, #b)::before, .card::after { content: 'q'; }",
        );
        assert_eq!(mixed.rules.len(), 4);
        assert_eq!(mixed.rules[0].specificity, Specificity { ids: 1, classes: 1, tags: 1 });
        assert_eq!(mixed.rules[1].specificity, Specificity { ids: 0, classes: 2, tags: 1 });
        assert_eq!(mixed.rules[2].specificity, Specificity { ids: 1, classes: 0, tags: 1 });
        assert_eq!(mixed.rules[3].specificity, Specificity { ids: 0, classes: 1, tags: 1 });
        let x = main
            .elements()
            .find(|e| e.name == "span" && e.attr("class") == Some("x"))
            .unwrap();
        let x_anc = [html_el, body, main];
        assert!(mixed.rules[0].selector.matches_pseudo(x, &x_anc, Pseudo::Before));
        // Dynamic pseudo-element selector parses but never matches.
        assert!(!mixed.rules[1].selector.matches_pseudo(main, &anc, Pseudo::After));

        // Legacy single-colon pseudo-elements still work.
        let legacy = Selector::parse(".card::before").unwrap();
        assert_eq!(legacy.pseudo, Pseudo::Before);
        let legacy_single = Selector::parse(".card:before").unwrap();
        assert_eq!(legacy_single.pseudo, Pseudo::Before);
    }

    #[test]
    fn malformed_selectors_are_ignored_without_breaking_rules() {
        for bad in [
            "",
            ".",
            "#[",
            "div >",
            "div > > p",
            ":nth-child()",
            ":nth-child(foo)",
            ":nth-child(2n+)",
            ":not()",
            ":not(.a,)",
            "div::",
            "div::unknown",
            "div[data-x",
            "div[data-x=]",
            "div..x",
            "div | span",
            ":not(",
        ] {
            assert!(Selector::parse(bad).is_none(), "expected invalid: {bad:?}");
        }
        let css = "div > { color: #ff0000; } p, .x::placeholder { color: #010203; } .after { color: #040506; }";
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.rules.len(), 2, "malformed branch must not add a rule");
        assert!(sheet.rules.iter().all(|r| r.selector.pseudo == Pseudo::None));
    }

    #[test]
    fn selector_lists_split_respecting_quotes_brackets_and_parens() {
        let css = "div[data-x='a,b'], .foo { color: #112233; } \
                   :is(.a, .b) span, :not(.x, .y) p { color: #445566; } \
                   [title=\"x, ) ( ]\"] { color: #778899; }";
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.rules.len(), 5, "split each selector branch");
        assert_eq!(sheet.rules[0].selector.parts[0].attrs.len(), 1);
        let doc = html::parse(
            "<html><body><div data-x='a,b'></div><div class='foo'></div><p class='p'></p>\
             <div class='a'><span id='s'></span></div><div class='x'><p id='p2'></p></div>\
             <div title='x, ) ( ]'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let div = doc.find("div").unwrap();
        let anc = [html_el, body];
        assert!(sheet.rules[0].selector.matches(div, &anc));
        let foo = body
            .elements()
            .find(|e| e.name == "div" && e.attr("class") == Some("foo"))
            .unwrap();
        assert!(sheet.rules[1].selector.matches(foo, &anc));
        let span = find_id(body, "s");
        let a_div = body
            .elements()
            .find(|e| e.name == "div" && e.attr("class") == Some("a"))
            .unwrap();
        assert!(sheet.rules[2].selector.matches(span, &[html_el, body, a_div]));
        let p2 = find_id(body, "p2");
        let x_div = body
            .elements()
            .find(|e| e.name == "div" && e.attr("class") == Some("x"))
            .unwrap();
        // `:not(.x, .y)` matches ancestors other than `.x`; the p itself is not .x.
        assert!(sheet.rules[2].selector.matches(span, &[html_el, body, a_div]));
        assert!(!sheet.rules[2].selector.matches(p2, &[html_el, body, x_div]));
        let titled = body
            .elements()
            .find(|e| e.name == "div" && e.attr("title").is_some())
            .unwrap();
        assert!(sheet.rules[4].selector.matches(titled, &anc));
    }

    #[test]
    fn stylesheet_sibling_and_structural_selectors_apply_in_cascade() {
        let css = "li + li { margin-top: 17px; } li:nth-child(2) { color: #112233; } li:first-child { color: #445566; } li:not(.skip) { background-color: #010203; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><ul><li id='a' class='skip'>A</li><li id='b'>B</li><li id='c'>C</li></ul></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let ul = doc.find("ul").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let us = compute_style(ul, &bs, sheets, 16.0, vp(), &[html_el, body]);
        let a = find_id(body, "a");
        let b = find_id(body, "b");
        let c = find_id(body, "c");
        let anc = [html_el, body, ul];
        let sa = compute_style(a, &us, sheets, 16.0, vp(), &anc);
        let sb = compute_style(b, &us, sheets, 16.0, vp(), &anc);
        let sc = compute_style(c, &us, sheets, 16.0, vp(), &anc);
        assert_eq!(sa.margin_top, 4.0, "UA li margin");
        assert_eq!(sb.margin_top, 17.0);
        assert_eq!(sc.margin_top, 17.0);
        assert_eq!(sa.color, Color::rgb(0x44, 0x55, 0x66));
        assert_eq!(sb.color, Color::rgb(0x11, 0x22, 0x33));
        assert_eq!(sa.background, None, "li.skip excluded from :not(.skip)");
        assert_eq!(sb.background, Some(Color::rgb(0x01, 0x02, 0x03)));
        assert_eq!(sc.background, Some(Color::rgb(0x01, 0x02, 0x03)));
    }

    #[test]
    fn where_and_is_specificity_in_cascade() {
        let css = ":where(#hero) { color: #00ff00; } .c { color: #ff0000; } :is(#hero) { font-size: 20px; } .c { font-size: 10px; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse("<html><body><div id='hero' class='c'>x</div></body></html>");
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let div = doc.find("div").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let ds = compute_style(div, &bs, sheets, 16.0, vp(), &[html_el, body]);
        assert_eq!(ds.color, Color::rgb(0xff, 0, 0), ":where has zero specificity");
        assert_eq!(ds.font_size, 20.0, ":is(#hero) beats .c");
    }

    #[test]
    fn css_escape_sequences_in_selectors() {
        let doc = html::parse(
            "<html><body><div class='foo.bar' id='a:b'></div><div class='123'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let divs: Vec<_> = body.elements().filter(|e| e.name == "div").collect();
        let anc = [html_el, body];
        assert!(Selector::parse(".foo\\.bar").unwrap().matches(divs[0], &anc));
        assert!(Selector::parse("#a\\:b").unwrap().matches(divs[0], &anc));
        assert!(Selector::parse(".\\31 23").unwrap().matches(divs[1], &anc));
    }

    #[test]
    fn extracts_title() {
        let doc = html::parse("<html><head><title>  Hello\n  World </title></head></html>");
        assert_eq!(document_title(&doc).as_deref(), Some("Hello World"));
    }

    #[test]
    fn parses_table_and_modern_display_keywords() {
        let cases = [
            ("table", Display::Table),
            ("table-row", Display::TableRow),
            ("table-cell", Display::TableCell),
            ("table-row-group", Display::TableRowGroup),
            ("table-header-group", Display::TableHeaderGroup),
            ("table-footer-group", Display::TableFooterGroup),
            ("table-caption", Display::TableCaption),
            ("inline-table", Display::InlineTable),
            ("inline-block", Display::InlineBlock),
            ("list-item", Display::ListItem),
            ("block", Display::Block),
            ("none", Display::None),
        ];
        for (keyword, expected) in cases {
            let css = format!(".x {{ display: {keyword}; }}");
            let sheet = parse_stylesheet(&css);
            let doc = html::parse("<body><div class='x'>x</div></body>");
            let body = doc.find("body").unwrap();
            let initial = ComputedStyle::initial();
            let bs = compute_style(body, &initial, &[], 16.0, vp(), &[]);
            let div = doc.find("div").unwrap();
            let ds = compute_style(div, &bs, std::slice::from_ref(&sheet), 16.0, vp(), &[body]);
            assert_eq!(ds.display, expected, "keyword {keyword}");
        }
    }

    #[test]
    fn presentational_attributes_are_low_priority_hints() {
        let doc = html::parse(
            "<body bgcolor='#f6f6ef'>\
             <font color='red' size='+1' face='Arial'>x</font>\
             <div align='center' hidden>y</div>\
             <table bgcolor='#000000' width='50%' cellspacing='0'>\
               <tr><td valign='top' nowrap width='100'>z</td></tr>\
             </table></body>",
        );
        let initial = ComputedStyle::initial();
        let body = doc.find("body").unwrap();
        let bs = compute_style(body, &initial, &[], 16.0, vp(), &[]);
        assert_eq!(bs.background, Some(Color::rgb(0xf6, 0xf6, 0xef)));
        assert_eq!(bs.margin_top, 8.0);

        let font = doc.find("font").unwrap();
        let fs = compute_style(font, &bs, &[], 16.0, vp(), &[body]);
        assert_eq!(fs.color, Color::rgb(255, 0, 0));
        assert!((fs.font_size - 19.2).abs() < 0.01, "font size +1: {}", fs.font_size);
        assert_eq!(fs.font_family.as_deref(), Some("arial"));

        let div = doc.find("div").unwrap();
        let ds = compute_style(div, &bs, &[], 16.0, vp(), &[body]);
        assert_eq!(ds.display, Display::None, "hidden attribute");
        // Div itself is display:none, align hint still computed.
        assert_eq!(ds.text_align, TextAlign::Center);

        let table = doc.find("table").unwrap();
        let ts = compute_style(table, &bs, &[], 16.0, vp(), &[body]);
        assert_eq!(ts.display, Display::Table);
        assert_eq!(ts.background, Some(Color::BLACK));
        assert_eq!(ts.width, Some(Length::Percent(50.0)));

        let tr = table.find("tr").unwrap();
        let trs = compute_style(tr, &ts, &[], 16.0, vp(), &[body, table]);
        let td = tr.find("td").unwrap();
        let tds = compute_style(td, &trs, &[], 16.0, vp(), &[body, table, tr]);
        assert_eq!(tds.display, Display::TableCell);
        assert_eq!(tds.vertical_align, VerticalAlign::Top);
        assert!(tds.nowrap);
        assert_eq!(tds.width, Some(Length::Px(100.0)));

        // Author CSS beats presentational hints; inline beats both.
        let sheet = parse_stylesheet("body { background-color: #123456; } td { vertical-align: bottom; }");
        let bs2 = compute_style(body, &initial, std::slice::from_ref(&sheet), 16.0, vp(), &[]);
        assert_eq!(bs2.background, Some(Color::rgb(0x12, 0x34, 0x56)));
        let doc2 = html::parse("<body><table><tr><td valign='top' style='vertical-align:middle'>q</td></tr></table></body>");
        let b2 = doc2.find("body").unwrap();
        let bs3 = compute_style(b2, &initial, &[], 16.0, vp(), &[]);
        let t2 = doc2.find("table").unwrap();
        let ts2 = compute_style(t2, &bs3, &[], 16.0, vp(), &[b2]);
        let r2 = t2.find("tr").unwrap();
        let trs2 = compute_style(r2, &ts2, &[], 16.0, vp(), &[b2, t2]);
        let c2 = r2.find("td").unwrap();
        let cs2 = compute_style(c2, &trs2, std::slice::from_ref(&sheet), 16.0, vp(), &[b2, t2, r2]);
        assert_eq!(cs2.vertical_align, VerticalAlign::Middle);
    }

    #[test]
    fn ua_stylesheet_covers_tables_and_legacy_tags() {
        assert_eq!(default_display("table"), Display::Table);
        assert_eq!(default_display("thead"), Display::TableHeaderGroup);
        assert_eq!(default_display("tbody"), Display::TableRowGroup);
        assert_eq!(default_display("tfoot"), Display::TableFooterGroup);
        assert_eq!(default_display("tr"), Display::TableRow);
        assert_eq!(default_display("td"), Display::TableCell);
        assert_eq!(default_display("th"), Display::TableCell);
        assert_eq!(default_display("caption"), Display::TableCaption);
        assert_eq!(default_display("center"), Display::Block);
        assert_eq!(default_display("li"), Display::ListItem);
        for hidden in ["head", "title", "style", "script", "meta", "link", "col", "colgroup"] {
            assert_eq!(default_display(hidden), Display::None, "{hidden}");
        }
        assert_eq!(default_display("b"), Display::Inline);
        assert_eq!(default_display("nobr"), Display::Inline);

        let doc = html::parse(
            "<body><center>c</center><b>b</b><i>i</i><u>u</u><s>s</s><tt>t</tt><nobr>n</nobr>\
             <big>B</big><small>s</small><th>H</th></body>",
        );
        let initial = ComputedStyle::initial();
        let body = doc.find("body").unwrap();
        let bs = compute_style(body, &initial, &[], 16.0, vp(), &[]);
        let style_of = |tag: &str| {
            let el = doc
                .find(tag)
                .unwrap_or_else(|| panic!("missing tag {tag}"));
            compute_style(el, &bs, &[], 16.0, vp(), &[body])
        };
        let center = style_of("center");
        assert_eq!(center.display, Display::Block);
        assert_eq!(center.text_align, TextAlign::Center);
        assert!(style_of("b").bold);
        assert!(style_of("i").italic);
        assert!(style_of("u").underline);
        assert!(style_of("tt").mono);
        assert!(style_of("nobr").nowrap);
        assert!((style_of("big").font_size - 19.2).abs() < 0.01);
        assert!((style_of("small").font_size - 13.6).abs() < 0.01);
        let th = style_of("th");
        assert!(th.bold);
        assert_eq!(th.text_align, TextAlign::Center);
        assert_eq!(th.display, Display::TableCell);
        assert!(!style_of("s").underline);
        assert!(style_of("s").strike);
    }

    #[test]
    fn resolves_calc_min_max_clamp_with_mixed_units() {
        let v = vp();
        let px = |s: &str, base: f32| {
            resolve_length(&parse_length(s).unwrap(), 16.0, 16.0, base, v)
        };
        assert_eq!(px("calc(100% - 20px)", 1000.0), 980.0);
        assert_eq!(px("calc(2rem + 10px)", 1000.0), 42.0);
        assert_eq!(px("calc(50% + 2vw)", 400.0), 220.0);
        assert_eq!(px("calc((100% - 20px) / 2)", 1000.0), 490.0);
        assert_eq!(px("calc(2 * 10px + 1em)", 0.0), 36.0);
        assert_eq!(px("min(calc(100% - 20px), 300px)", 1000.0), 300.0);
        assert_eq!(px("clamp(200px, 50%, 400px)", 1000.0), 400.0);
        assert_eq!(px("max(10vh, 2em)", 0.0), 80.0);
        assert!(parse_length("calc(100% - 20px)").is_some());
        assert!(parse_length("calc(10px + )").is_none());
        assert!(parse_length("calc(10px + 20)").is_none());
    }

    #[test]
    fn parses_visibility_word_break_aspect_ratio_and_border_sides() {
        let css = "\
            .a { visibility: hidden; word-break: break-all; overflow-wrap: break-word; }\
            .b { aspect-ratio: 16 / 9; text-decoration: line-through; }\
            .c { border-bottom: 2px solid #ff0000; border-left-width: 3px; }\
            .d { display: inline-block; }\
            .e { display: inline-table; }\
            .f { display: list-item; }\
            .g { gap: 10px 20px; }\
            .h { border-top: 1px solid #00ff00; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<body><div class='a'>a</div><div class='b'>b</div><div class='c'>c</div>\
             <div class='d'>d</div><div class='e'>e</div><div class='f'>f</div>\
             <div class='g'>g</div><div class='h'>h</div></body>",
        );
        let initial = ComputedStyle::initial();
        let body = doc.find("body").unwrap();
        let bs = compute_style(body, &initial, &[], 16.0, vp(), &[]);
        let divs: Vec<_> = body.elements().filter(|e| e.name == "div").collect();
        let sheets = std::slice::from_ref(&sheet);
        let st = |i: usize| compute_style(divs[i], &bs, sheets, 16.0, vp(), &[body]);
        let a = st(0);
        assert!(a.visibility_hidden);
        assert!(a.break_all);
        assert!(a.break_word);
        let b = st(1);
        assert!((b.aspect_ratio.unwrap() - 16.0 / 9.0).abs() < 0.001);
        assert!(b.strike);
        assert!(!b.underline);
        let c = st(2);
        // Per-side borders: bottom is 2px red, only left was given 3px width
        // (default black color). Legacy aggregate reports the widest side.
        assert_eq!(c.border_bottom_width, 2.0);
        assert_eq!(c.border_bottom_color, Color::rgb(255, 0, 0));
        assert_eq!(c.border_left_width, 3.0);
        assert_eq!(c.border_top_width, 0.0);
        assert_eq!(c.border_right_width, 0.0);
        assert_eq!(c.border_width, 3.0);
        assert_eq!(c.border_color, Color::BLACK);
        assert_eq!(st(3).display, Display::InlineBlock);
        assert_eq!(st(4).display, Display::InlineTable);
        assert_eq!(st(5).display, Display::ListItem);
        let g = st(6);
        assert_eq!(g.row_gap, 10.0);
        assert_eq!(g.column_gap, 20.0);
        let h = st(7);
        assert_eq!(h.border_width, 1.0);
        assert_eq!(h.border_color, Color::rgb(0, 255, 0));
    }

    #[test]
    fn parses_float_clear_offsets_and_list_style() {
        let css = "\
            .f { float: left; clear: right; position: relative; top: 5px; right: 10%; bottom: 2em; left: 3px; list-style-type: lower-alpha; }\
            .g { float: right; clear: both; }\
            .n { list-style: none; }\
            .o { list-style: upper-roman inside; }\
            .d { list-style-type: decimal; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<body><div class='f'>f</div><div class='g'>g</div>\
             <div class='n'>n</div><div class='o'>o</div><div class='d'>d</div></body>",
        );
        let initial = ComputedStyle::initial();
        let body = doc.find("body").unwrap();
        let bs = compute_style(body, &initial, &[], 16.0, vp(), &[]);
        let divs: Vec<_> = body.elements().filter(|e| e.name == "div").collect();
        let sheets = std::slice::from_ref(&sheet);
        let st = |i: usize| compute_style(divs[i], &bs, sheets, 16.0, vp(), &[body]);
        let f = st(0);
        assert_eq!(f.float, Float::Left);
        assert_eq!(f.clear, Clear::Right);
        assert_eq!(f.position, Position::Relative);
        assert_eq!(f.top, Some(Length::Px(5.0)));
        assert_eq!(f.right, Some(Length::Percent(10.0)));
        assert_eq!(f.bottom, Some(Length::Em(2.0)));
        assert_eq!(f.left, Some(Length::Px(3.0)));
        assert_eq!(f.list_style_type, ListStyleType::LowerAlpha);
        let g = st(1);
        assert_eq!(g.float, Float::Right);
        assert_eq!(g.clear, Clear::Both);
        assert_eq!(st(2).list_style_type, ListStyleType::None);
        assert_eq!(st(3).list_style_type, ListStyleType::UpperRoman);
        assert_eq!(st(4).list_style_type, ListStyleType::Decimal);

        // Presentational legacy attributes.
        let doc2 = html::parse(
            "<body><img id='l' align='left'><img id='r' align='right'><img id='m' align='middle'>\
             <br clear='all'><ul><li>x</li></ul><ol><li>y</li></ol></body>",
        );
        let b2 = doc2.find("body").unwrap();
        let bs2 = compute_style(b2, &initial, &[], 16.0, vp(), &[]);
        let imgs: Vec<_> = b2.elements().filter(|e| e.name == "img").collect();
        assert_eq!(
            compute_style(imgs[0], &bs2, &[], 16.0, vp(), &[b2]).float,
            Float::Left
        );
        assert_eq!(
            compute_style(imgs[1], &bs2, &[], 16.0, vp(), &[b2]).float,
            Float::Right
        );
        assert_eq!(
            compute_style(imgs[2], &bs2, &[], 16.0, vp(), &[b2]).float,
            Float::None
        );
        let br = b2.find("br").unwrap();
        assert_eq!(compute_style(br, &bs2, &[], 16.0, vp(), &[b2]).clear, Clear::Both);
        let ul = b2.find("ul").unwrap();
        assert_eq!(
            compute_style(ul, &bs2, &[], 16.0, vp(), &[b2]).list_style_type,
            ListStyleType::Disc
        );
        let ol = b2.find("ol").unwrap();
        assert_eq!(
            compute_style(ol, &bs2, &[], 16.0, vp(), &[b2]).list_style_type,
            ListStyleType::Decimal
        );
    }

    #[test]
    fn media_prefers_reduced_motion_is_supported() {
        let css = "\
            @media (prefers-reduced-motion: reduce) { .m { color: #ff0000; } }\
            @media (prefers-reduced-motion: no-preference) { .n { color: #00ff00; } }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse("<body><div class='m'>m</div><div class='n'>n</div></body>");
        let initial = ComputedStyle::initial();
        let body = doc.find("body").unwrap();
        let bs = compute_style(body, &initial, &[], 16.0, vp(), &[]);
        let divs: Vec<_> = body.elements().collect();
        let ms = compute_style(divs[0], &bs, std::slice::from_ref(&sheet), 16.0, vp(), &[body]);
        let ns = compute_style(divs[1], &bs, std::slice::from_ref(&sheet), 16.0, vp(), &[body]);
        assert_ne!(ms.color, Color::rgb(0xff, 0x00, 0x00));
        assert_eq!(ns.color, Color::rgb(0x00, 0xff, 0x00));
    }

    #[test]
    fn parser_handles_comments_strings_and_data_uris() {
        let css = "/* top */ .a::before { content: \"a;b}c /* keep */\"; color: red; } .b { color: /* x */ blue; }";
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.rules.len(), 2);
        let decls = &sheet.rules[0].declarations;
        assert!(decls
            .iter()
            .any(|(p, v, _)| p == "content" && v == "\"a;b}c /* keep */\""));
        assert!(decls.iter().any(|(p, v, _)| p == "color" && v == "red"));
        assert!(sheet.rules[1]
            .declarations
            .iter()
            .any(|(p, v, _)| p == "color" && v == "blue"));

        let css2 = "body { background: url(\"data:image/svg+xml;utf8,<svg>{}</svg>\"); color: #112233; } .after { color: #445566; }";
        let sheet2 = parse_stylesheet(css2);
        assert_eq!(sheet2.rules.len(), 2);
        assert_eq!(sheet2.rules[0].declarations.len(), 2);
        assert!(sheet2.rules[0].declarations[0].1.contains("data:image"));
        assert_eq!(sheet2.rules[0].declarations[1].1, "#112233");
        assert_eq!(sheet2.rules[1].declarations[0].1, "#445566");
    }

    #[test]
    fn declaration_parser_skips_bad_decls_and_handles_important_variants() {
        let decls = parse_declarations(
            "color red; : blue; foo; margin: 0; color: #112233 !IMPORTANT; padding: 1px ! important; border: 0 !important; background: url(\"a;b\")",
        );
        assert!(decls.iter().any(|(p, v, _)| p == "margin" && v == "0"));
        assert!(decls
            .iter()
            .any(|(p, v, imp)| p == "color" && v == "#112233" && *imp));
        assert!(decls
            .iter()
            .any(|(p, v, imp)| p == "padding" && v == "1px" && *imp));
        assert!(decls
            .iter()
            .any(|(p, v, imp)| p == "border" && v == "0" && *imp));
        assert!(decls
            .iter()
            .any(|(p, v, _)| p == "background" && v == "url(\"a;b\")"));
        assert!(!decls.iter().any(|(p, _, _)| p == "foo"));
        assert!(!decls.iter().any(|(p, _, _)| p == "color red"));

        let css = ".a { color: #111111; } .b { color: #222222 !IMPORTANT; } .c { color: #333333 ! important; }";
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.rules.len(), 3);
        assert!(!sheet.rules[0].declarations[0].2);
        assert!(sheet.rules[1].declarations[0].2);
        assert!(sheet.rules[2].declarations[0].2);
        assert_eq!(sheet.rules[1].declarations[0].1, "#222222");
        assert_eq!(sheet.rules[2].declarations[0].1, "#333333");
    }

    #[test]
    fn shorthand_resets_longhands() {
        let css = "\
            .a { margin-top: 5px; margin: 0; padding-left: 9px; padding: 2px; \
                 border: 2px solid red; border: none; \
                 background: linear-gradient(red, blue); background: url(x.png); \
                 font-weight: bold; font-style: italic; font-size: 30px; font: 12px Arial; \
                 flex-grow: 2; flex: none; gap: 10px; gap: 4px 6px; \
                 list-style-type: square; list-style: inside; \
                 border-radius: 5px; border-radius: 2px 3px; } \
            .b { background: linear-gradient(red, blue); background: #00ff00; \
                 border: 2px solid red; border-color: blue; } \
            .c { margin: 8px; margin-left: 2px; font: 700 16px 'Open Sans', sans-serif; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='a'></div><div class='b'></div><div class='c'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let divs: Vec<_> = body.elements().collect();
        let sa = compute_style(divs[0], &bs, sheets, 16.0, vp(), &[html_el, body]);
        let sb = compute_style(divs[1], &bs, sheets, 16.0, vp(), &[html_el, body]);
        let sc = compute_style(divs[2], &bs, sheets, 16.0, vp(), &[html_el, body]);
        assert_eq!(sa.margin_top, 0.0);
        assert_eq!(sa.margin_left, 0.0);
        assert_eq!(sa.padding_left, 2.0);
        assert_eq!(sa.border_width, 0.0);
        assert_eq!(sa.background, None);
        assert!(sa.background_gradient.is_none());
        assert!(!sa.bold);
        assert!(!sa.italic);
        assert_eq!(sa.font_size, 12.0);
        assert_eq!(sa.font_family.as_deref(), Some("arial"));
        assert_eq!(sa.flex_grow, 0.0);
        assert_eq!(sa.flex_shrink, 0.0);
        assert_eq!(sa.row_gap, 4.0);
        assert_eq!(sa.column_gap, 6.0);
        assert_eq!(sa.list_style_type, ListStyleType::Disc);
        assert_eq!(sa.border_radius, Some(Length::Px(2.0)));

        assert_eq!(sb.background, Some(Color::rgb(0, 255, 0)));
        assert!(sb.background_gradient.is_none());
        assert_eq!(sb.border_width, 2.0);
        assert_eq!(sb.border_color, Color::rgb(0, 0, 255));

        assert_eq!(sc.margin_top, 8.0);
        assert_eq!(sc.margin_right, 8.0);
        assert_eq!(sc.margin_bottom, 8.0);
        assert_eq!(sc.margin_left, 2.0);
        assert_eq!(sc.font_size, 16.0);
        assert!(sc.bold);
        assert_eq!(sc.font_family.as_deref(), Some("open sans"));
    }

    #[test]
    fn css_wide_keywords_and_inheritance_sanity() {
        let css = "\
            body { color: #112233; font-family: Georgia, serif; font-size: 20px; font-weight: bold; \
                   font-style: italic; line-height: 2; text-align: center; white-space: nowrap; \
                   list-style-type: square; visibility: hidden; cursor: pointer; margin-top: 7px; \
                   padding-left: 5px; background: #010203; display: flex; position: relative; } \
            .inh { color: inherit; font: inherit; margin: inherit; display: inherit; visibility: inherit; \
                   list-style: inherit; cursor: inherit; } \
            .ini { color: initial; font-size: initial; margin: unset; padding: initial; background: initial; \
                   display: initial; position: unset; list-style: unset; visibility: initial; \
                   white-space: initial; text-align: initial; line-height: initial; font-weight: initial; } \
            .uns { color: unset; margin: unset; background: unset; text-align: revert; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='inh'></div><div class='ini'></div><div class='uns'></div>\
             <div class='plain'><span class='child'>x</span></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        assert_eq!(bs.background, Some(Color::rgb(0x01, 0x02, 0x03)));
        assert_eq!(bs.display, Display::Flex);
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let inh = compute_style(divs[0], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(inh.color, Color::rgb(0x11, 0x22, 0x33));
        assert_eq!(inh.font_size, 20.0);
        assert!(inh.bold && inh.italic);
        assert_eq!(inh.font_family.as_deref(), Some("georgia"));
        assert_eq!(inh.line_height_mult, 2.0);
        assert_eq!(inh.text_align, TextAlign::Center);
        assert!(inh.nowrap);
        assert!(inh.visibility_hidden);
        assert_eq!(inh.list_style_type, ListStyleType::Square);
        assert_eq!(inh.cursor.as_deref(), Some("pointer"));
        assert_eq!(inh.margin_top, 7.0);
        assert_eq!(inh.margin_right, 8.0);
        assert_eq!(inh.display, Display::Flex);

        let ini = compute_style(divs[1], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(ini.color, ComputedStyle::initial().color);
        assert_eq!(ini.font_size, 16.0);
        assert_eq!(ini.margin_top, 0.0);
        assert_eq!(ini.padding_left, 0.0);
        assert_eq!(ini.background, None);
        assert_eq!(ini.display, Display::Inline);
        assert_eq!(ini.position, Position::Static);
        assert_eq!(ini.list_style_type, ListStyleType::Square, "unset inherits list-style");
        assert!(!ini.visibility_hidden);
        assert!(!ini.nowrap);
        assert_eq!(ini.text_align, TextAlign::Left);
        assert_eq!(ini.line_height_mult, 1.5);
        assert!(!ini.bold);

        let uns = compute_style(divs[2], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(uns.color, Color::rgb(0x11, 0x22, 0x33));
        assert_eq!(uns.margin_top, 0.0);
        assert_eq!(uns.background, None);
        assert_eq!(uns.text_align, TextAlign::Center);

        // Non-inherited properties don't leak into plain children.
        let plain = compute_style(divs[3], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(plain.color, Color::rgb(0x11, 0x22, 0x33));
        assert_eq!(plain.font_size, 20.0);
        assert_eq!(plain.font_family.as_deref(), Some("georgia"));
        assert!(plain.bold && plain.italic);
        assert_eq!(plain.line_height_mult, 2.0);
        assert_eq!(plain.text_align, TextAlign::Center);
        assert!(plain.nowrap && plain.visibility_hidden);
        assert_eq!(plain.list_style_type, ListStyleType::Square);
        assert_eq!(plain.cursor.as_deref(), Some("pointer"));
        assert_eq!(plain.display, Display::Block);
        assert_eq!(plain.position, Position::Static);
        assert_eq!(plain.margin_top, 0.0);
        assert_eq!(plain.margin_left, 0.0);
        assert_eq!(plain.padding_left, 0.0);
        assert_eq!(plain.border_width, 0.0);
        assert_eq!(plain.background, None);
    }

    #[test]
    fn current_color_resolves_for_color_background_and_borders() {
        let css = "\
            .a { color: #ff0000; border: 2px solid currentColor; background-color: currentColor; } \
            .b { border-color: currentColor; color: #ff0000; color: currentColor; } \
            .c { color: #00ff00; border-top: 1px solid currentColor; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body style='color: #0000ff'><div class='a'></div><div class='b'></div><div class='c'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        assert_eq!(bs.color, Color::rgb(0, 0, 255));
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let a = compute_style(divs[0], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(a.color, Color::rgb(255, 0, 0));
        assert_eq!(a.border_color, Color::rgb(255, 0, 0));
        assert_eq!(a.background, Some(Color::rgb(255, 0, 0)));
        assert_eq!(a.border_width, 2.0);
        let b = compute_style(divs[1], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(b.color, Color::rgb(0, 0, 255), "color: currentColor inherits");
        assert_eq!(b.border_color, Color::rgb(0, 0, 255));
        let c = compute_style(divs[2], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(c.color, Color::rgb(0, 255, 0));
        assert_eq!(c.border_color, Color::rgb(0, 255, 0));
        assert_eq!(c.border_width, 1.0);
    }

    #[test]
    fn full_named_colors_hex_rgb_space_syntax_and_hsl() {
        assert_eq!(parse_color("CornflowerBlue"), Some(Color::rgb(100, 149, 237)));
        assert_eq!(parse_color("darkslategrey"), Some(Color::rgb(47, 79, 79)));
        assert_eq!(parse_color("REBECCAPURPLE"), Some(Color::rgb(102, 51, 153)));
        assert_eq!(parse_color("aliceblue"), Some(Color::rgb(240, 248, 255)));
        assert_eq!(parse_color("yellowgreen"), Some(Color::rgb(154, 205, 50)));
        assert_eq!(
            parse_color("#1234"),
            Some(Color::rgba(0x11, 0x22, 0x33, 0x44))
        );
        assert_eq!(
            parse_color("#11223380"),
            Some(Color::rgba(0x11, 0x22, 0x33, 0x80))
        );
        assert_eq!(
            parse_color("rgb(255 0 0 / 50%)"),
            Some(Color::rgba(255, 0, 0, 128))
        );
        assert_eq!(
            parse_color("rgba(100%, 0%, 0%, 0.25)"),
            Some(Color::rgba(255, 0, 0, 64))
        );
        assert_eq!(
            parse_color("rgb(300, -5, 0)"),
            Some(Color::rgb(255, 0, 0))
        );
        assert_eq!(parse_color("hsl(120, 100%, 50%)"), Some(Color::rgb(0, 255, 0)));
        assert_eq!(
            parse_color("hsl(240 100% 50% / 50%)"),
            Some(Color::rgba(0, 0, 255, 128))
        );
        assert_eq!(parse_color("hsla(0, 0%, 50%, 0.5)"), Some(Color::rgba(128, 128, 128, 128)));
        assert_eq!(parse_color("#12"), None);
        assert_eq!(parse_color("rgb(1, 2)"), None);
        assert_eq!(parse_color("hsl(120, 100%, 50%"), None);
        assert_eq!(parse_color("notacolor"), None);
    }

    #[test]
    fn units_font_relative_lengths_pct_margins_and_line_height() {
        let v = vp();
        let px = |s: &str, base: f32, fs: f32, root: f32| {
            resolve_length(&parse_length(s).unwrap(), fs, root, base, v)
        };
        assert_eq!(px("1in", 0.0, 16.0, 16.0), 96.0);
        assert_eq!(px("1pc", 0.0, 16.0, 16.0), 16.0);
        assert!((px("1cm", 0.0, 16.0, 16.0) - 37.795).abs() < 0.05);
        assert!((px("1mm", 0.0, 16.0, 16.0) - 3.7795).abs() < 0.05);
        assert!((px("1q", 0.0, 16.0, 16.0) - 0.9449).abs() < 0.05);
        assert_eq!(px("12pt", 0.0, 16.0, 16.0), 16.0);
        assert_eq!(px("2em", 0.0, 10.0, 16.0), 20.0);
        assert_eq!(px("2rem", 0.0, 10.0, 20.0), 40.0);
        assert_eq!(px("50%", 300.0, 10.0, 20.0), 150.0);
        assert_eq!(px("calc(2em + 1rem)", 0.0, 10.0, 20.0), 40.0);

        let css = "\
            html { font-size: 20px; } \
            .a { font-size: 10px; width: 2em; } \
            .b { width: 2em; font-size: 10px; } \
            .c { font-size: 150%; line-height: 150%; } \
            .d { font-size: 1.5rem; } \
            .e { margin-left: 10%; } \
            .f { line-height: 20px; font-size: 10px; } \
            .g { font-size: 0.5em; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div><div class='g'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        assert_eq!(hs.font_size, 20.0);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let root = hs.font_size;
        let a = compute_style(divs[0], &bs, sheets, root, vp(), &anc);
        assert_eq!(a.font_size, 10.0);
        assert_eq!(a.width, Some(Length::Em(2.0)));
        assert_eq!(resolve_length(a.width.as_ref().unwrap(), a.font_size, root, 0.0, v), 20.0);
        let b = compute_style(divs[1], &bs, sheets, root, vp(), &anc);
        assert_eq!(b.font_size, 10.0);
        assert_eq!(resolve_length(b.width.as_ref().unwrap(), b.font_size, root, 0.0, v), 20.0);
        let c = compute_style(divs[2], &bs, sheets, root, vp(), &anc);
        assert_eq!(c.font_size, 30.0);
        assert!((c.line_height_mult - 1.5).abs() < 0.001);
        let d = compute_style(divs[3], &bs, sheets, root, vp(), &anc);
        assert_eq!(d.font_size, 30.0);
        let e = compute_style(divs[4], &bs, sheets, root, vp(), &anc);
        assert_eq!(e.margin_left, 100.0, "10% of 1000px viewport width");
        let f = compute_style(divs[5], &bs, sheets, root, vp(), &anc);
        assert!((f.line_height_mult - 2.0).abs() < 0.001);
        let g = compute_style(divs[6], &bs, sheets, root, vp(), &anc);
        assert_eq!(g.font_size, 10.0);
    }

    #[test]
    fn media_queries_width_height_not_comma_and_color_scheme() {
        let css = "\
            @media (min-width: 600px) { .w { color: #111111; } } \
            @media (max-width: 500px) { .w { color: #222222; } } \
            @media (min-width: 400px) and (max-width: 700px) { .h { color: #333333; } } \
            @media print, screen and (min-width: 900px) { .c { color: #444444; } } \
            @media not screen { .n { color: #555555; } } \
            @media (prefers-color-scheme: light) { .l { color: #666666; } } \
            @media (prefers-color-scheme: dark) { .d { color: #777777; } } \
            @media (width >= 600px) { .r { color: #888888; } } \
            @media (min-height: 700px) { .mh { color: #999999; } }";
        let wide = parse_stylesheet_with_viewport(css, Viewport { width: 650.0, height: 800.0 });
        let classes = |s: &StyleSheet| -> Vec<String> {
            s.rules
                .iter()
                .map(|r| r.selector.parts[0].classes.join("."))
                .collect()
        };
        assert_eq!(
            classes(&wide),
            vec!["w", "h", "l", "r", "mh"],
            "wide viewport matches"
        );
        let narrow = parse_stylesheet_with_viewport(css, Viewport { width: 450.0, height: 600.0 });
        assert_eq!(classes(&narrow), vec!["w", "h", "l"], "narrow viewport matches");
    }

    #[test]
    fn supports_conditions_apply_and_skip() {
        let css = "\
            @supports (display: flex) { .a { color: #111111; } } \
            @supports (display: grid) { .b { color: #222222; } } \
            @supports not (display: grid) { .c { color: #333333; } } \
            @supports (display: flex) and (color: red) { .d { color: #444444; } } \
            @supports (unknown-prop: x) { .e { color: #555555; } } \
            @supports (display: grid) or (display: block) { .f { color: #666666; } } \
            @supports (--custom: 1) { .g { color: #777777; } } \
            @supports ((display: flex) and (not (display: grid))) { .h { color: #888888; } }";
        let sheet = parse_stylesheet(css);
        let classes: Vec<String> = sheet
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes.join("."))
            .collect();
        assert_eq!(classes, vec!["a", "b", "d", "f", "g"]);
    }

    #[test]
    fn at_rules_nested_unknown_and_statement_are_safe() {
        let css = "\
            @import url('x;y.css'); @charset \"utf-8\"; @namespace svg url(x); \
            @keyframes spin { from { opacity: 0 } to { opacity: 1 } } \
            @-webkit-keyframes spin { 0% { transform: rotate(0) } } \
            @font-face { font-family: 'Test'; src: url(\"/t.ttf\"); } \
            @layer base { .in-layer { color: #111111; } } \
            @media screen { @media (min-width: 500px) { .nested { color: #222222; } } } \
            @unknown foo { .no { color: red; } } \
            .after { color: #333333; }";
        let sheet = parse_stylesheet_with_viewport(css, Viewport { width: 800.0, height: 600.0 });
        assert_eq!(sheet.font_faces.len(), 1);
        assert_eq!(sheet.font_faces[0].family, "Test");
        assert_eq!(sheet.font_faces[0].url, "/t.ttf");
        let classes: Vec<String> = sheet
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes.join("."))
            .collect();
        assert_eq!(classes, vec!["in-layer", "nested", "after"]);
    }

    #[test]
    fn var_fallbacks_nested_commas_parens_cycles_and_invalid() {
        let css = "\
            :root { --fg: #112233; --bg: var(--missing, #445566); \
                    --fn: rgb(1, 2, 3); --cycle-a: var(--cycle-b); --cycle-b: var(--cycle-a); } \
            .a { color: var(--fg); background-color: var(--missing, rgb(10, 20, 30)); } \
            .b { color: var(--nope, rgb(1, 2, 3)); } \
            .e { color: var(--bg); } \
            .q { color: VAR(--fg); } \
            .c { color: var(--cycle-a, #abcdef); } \
            .d { color: var(--missing); } \
            .n { background-color: var(--fn); }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body style='color: #123456'><div class='a'></div><div class='b'></div>\
             <div class='e'></div><div class='q'></div><div class='c'></div><div class='d'></div>\
             <div class='n'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        assert_eq!(bs.color, Color::rgb(0x12, 0x34, 0x56));
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let a = compute_style(divs[0], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(a.color, Color::rgb(0x11, 0x22, 0x33));
        assert_eq!(a.background, Some(Color::rgb(10, 20, 30)));
        let b = compute_style(divs[1], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(b.color, Color::rgb(1, 2, 3));
        let e = compute_style(divs[2], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(e.color, Color::rgb(0x44, 0x55, 0x66));
        let q = compute_style(divs[3], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(q.color, Color::rgb(0x11, 0x22, 0x33));
        let c = compute_style(divs[4], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(c.color, Color::rgb(0x12, 0x34, 0x56), "cyclic var falls back to unset/inherit");
        let d = compute_style(divs[5], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(d.color, Color::rgb(0x12, 0x34, 0x56));
        let n = compute_style(divs[6], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(n.background, Some(Color::rgb(1, 2, 3)));
    }

    #[test]
    fn important_cascade_beats_inline_normal_and_handles_whitespace() {
        let sheet = parse_stylesheet(
            ".x { color: #112233 !  IMPORTANT; } .y { color: #445566 !important; }",
        );
        let doc = html::parse(
            "<html><body><div class='x' style='color:#ff0000'></div>\
             <div class='y' style='color:#00ff00 !important'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let x = compute_style(divs[0], &bs, sheets, 16.0, vp(), &anc);
        let y = compute_style(divs[1], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(x.color, Color::rgb(0x11, 0x22, 0x33));
        assert_eq!(y.color, Color::rgb(0x00, 0xff, 0x00));
    }

    #[test]
    fn per_side_border_longhands_and_aggregate() {
        let css = "\
            .a { border-bottom: 2px solid #ff0000; } \
            .b { border-left-color: #00ff00; } \
            .c { border-top-width: 5px; } \
            .d { border-right-style: solid; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='a'></div><div class='b'></div><div class='c'></div><div class='d'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let st = |i: usize| compute_style(divs[i], &bs, sheets, 16.0, vp(), &anc);
        let a = st(0);
        assert_eq!(a.border_bottom_width, 2.0);
        assert_eq!(a.border_bottom_color, Color::rgb(255, 0, 0));
        assert_eq!(a.side_style(BorderSide::Bottom), BorderStyle::Solid);
        assert_eq!(a.border_top_width, 0.0);
        assert_eq!(a.border_right_width, 0.0);
        assert_eq!(a.border_left_width, 0.0);
        assert_eq!(a.side_color(BorderSide::Bottom), Color::rgb(255, 0, 0));
        assert_eq!(a.side_color(BorderSide::Left), Color::BLACK);
        assert_eq!(a.border_width, 2.0);
        assert_eq!(a.border_color, Color::rgb(255, 0, 0));
        assert_eq!(a.border_horizontal(), 0.0);
        assert_eq!(a.border_vertical(), 2.0);

        let b = st(1);
        assert_eq!(b.border_left_color, Color::rgb(0, 255, 0));
        assert_eq!(b.border_left_width, 0.0);
        assert_eq!(b.border_top_color, Color::BLACK);
        assert_eq!(b.border_width, 0.0);
        assert_eq!(b.side_color(BorderSide::Left), Color::rgb(0, 255, 0));
        assert_eq!(b.border_color, Color::rgb(0, 255, 0));

        let c = st(2);
        assert_eq!(c.border_top_width, 5.0);
        assert_eq!(c.border_width, 5.0);
        assert_eq!(c.border_color, Color::BLACK);
        assert_eq!(c.border_vertical(), 5.0);
        assert_eq!(c.border_horizontal(), 0.0);

        let d = st(3);
        assert_eq!(d.side_style(BorderSide::Right), BorderStyle::Solid);
        assert_eq!(d.border_right_width, 3.0, "style-only defaults to medium");
        assert_eq!(d.border_width, 3.0);
        assert_eq!(d.border_top_width, 0.0);
    }

    #[test]
    fn border_shorthand_all_sides_and_side_reset() {
        let css = "\
            .a { border: 1px solid #112233; } \
            .b { border: 2px dashed #445566; border-bottom: none; } \
            .c { border: 2px solid #ff0000; border-bottom-color: #00ff00; border-left: 0; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='a'></div><div class='b'></div><div class='c'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let st = |i: usize| compute_style(divs[i], &bs, sheets, 16.0, vp(), &anc);
        let a = st(0);
        for side in BorderSide::all() {
            assert_eq!(a.side_width(side), 1.0);
            assert_eq!(a.side_color(side), Color::rgb(0x11, 0x22, 0x33));
            assert_eq!(a.side_style(side), BorderStyle::Solid);
        }
        assert_eq!(a.border_horizontal(), 2.0);
        assert_eq!(a.border_vertical(), 2.0);
        assert_eq!(a.border_width, 1.0);
        assert_eq!(a.border_color, Color::rgb(0x11, 0x22, 0x33));

        let b = st(1);
        assert_eq!(b.side_width(BorderSide::Top), 2.0);
        assert_eq!(b.side_width(BorderSide::Right), 2.0);
        assert_eq!(b.side_width(BorderSide::Left), 2.0);
        assert_eq!(b.side_width(BorderSide::Bottom), 0.0);
        assert_eq!(b.side_style(BorderSide::Bottom), BorderStyle::None);
        assert_eq!(b.side_style(BorderSide::Top), BorderStyle::Dashed);
        assert_eq!(b.side_color(BorderSide::Top), Color::rgb(0x44, 0x55, 0x66));
        assert_eq!(b.border_width, 2.0);
        assert_eq!(b.border_color, Color::rgb(0x44, 0x55, 0x66));

        let c = st(2);
        assert_eq!(c.side_width(BorderSide::Left), 0.0);
        assert_eq!(c.side_width(BorderSide::Bottom), 2.0);
        assert_eq!(c.side_color(BorderSide::Bottom), Color::rgb(0, 255, 0));
        assert_eq!(c.side_color(BorderSide::Top), Color::rgb(255, 0, 0));
        // Max widths tie across bottom/right/top; tie order prefers bottom.
        assert_eq!(c.border_width, 2.0);
        assert_eq!(c.border_color, Color::rgb(0, 255, 0));
    }

    #[test]
    fn border_width_and_style_four_value_mapping() {
        let css = "\
            .a { border-width: 1px 2px 3px 4px; border-style: solid dashed dotted double; } \
            .b { border-width: thin medium thick; border-style: solid; } \
            .c { border-style: none; border-top-width: 5px; } \
            .d { border-width: 5px; border-style: none; } \
            .e { border-width: 4px; border-style: solid; } \
            .f { border-style: solid; } \
            .g { border-color: #111111 #222222 #333333 #444444; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div><div class='g'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let st = |i: usize| compute_style(divs[i], &bs, sheets, 16.0, vp(), &anc);
        let a = st(0);
        assert_eq!(a.border_top_width, 1.0);
        assert_eq!(a.border_right_width, 2.0);
        assert_eq!(a.border_bottom_width, 3.0);
        assert_eq!(a.border_left_width, 4.0);
        assert_eq!(a.border_top_style, BorderStyle::Solid);
        assert_eq!(a.border_right_style, BorderStyle::Dashed);
        assert_eq!(a.border_bottom_style, BorderStyle::Dotted);
        assert_eq!(a.border_left_style, BorderStyle::Double);
        assert_eq!(a.border_width, 4.0);
        assert_eq!(a.border_color, Color::BLACK);

        let b = st(1);
        assert_eq!(b.border_top_width, 1.0);
        assert_eq!(b.border_right_width, 3.0);
        assert_eq!(b.border_bottom_width, 5.0);
        assert_eq!(b.border_left_width, 3.0);
        assert_eq!(b.border_width, 5.0);

        let c = st(2);
        assert_eq!(c.border_top_style, BorderStyle::None);
        assert_eq!(c.border_top_width, 0.0, "explicit none keeps width 0");
        assert_eq!(c.border_top_width_specified, Some(5.0));

        let d = st(3);
        assert_eq!(d.border_width, 0.0);
        assert_eq!(d.border_left_width, 0.0);
        assert_eq!(d.border_left_style, BorderStyle::None);

        let e = st(4);
        assert_eq!(e.border_top_width, 4.0);
        assert_eq!(e.border_left_width, 4.0);
        assert_eq!(e.border_width, 4.0);

        let f = st(5);
        for side in BorderSide::all() {
            assert_eq!(f.side_width(side), 3.0, "style-only defaults to medium=3");
            assert_eq!(f.side_style(side), BorderStyle::Solid);
        }

        let g = st(6);
        assert_eq!(g.border_top_color, Color::rgb(0x11, 0x11, 0x11));
        assert_eq!(g.border_right_color, Color::rgb(0x22, 0x22, 0x22));
        assert_eq!(g.border_bottom_color, Color::rgb(0x33, 0x33, 0x33));
        assert_eq!(g.border_left_color, Color::rgb(0x44, 0x44, 0x44));
        assert_eq!(g.border_color, Color::rgb(0x44, 0x44, 0x44));
    }

    #[test]
    fn side_shorthand_override_and_style_none_order() {
        let css = "\
            .a { border: 2px solid #111111; border-left: 4px dotted #222222; } \
            .b { border-top-width: 5px; border-top-style: solid; } \
            .c { border-top-style: solid; border-top-width: 5px; } \
            .d { border-top-width: 5px; border-top-style: none; } \
            .e { border-top-style: none; border-top-width: 5px; } \
            .f { border-top-width: 0; border-top-style: solid; } \
            .g { border-right: 2px solid #ff0000; border-right-style: none; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div><div class='g'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let st = |i: usize| compute_style(divs[i], &bs, sheets, 16.0, vp(), &anc);
        let a = st(0);
        assert_eq!(a.side_width(BorderSide::Left), 4.0);
        assert_eq!(a.side_color(BorderSide::Left), Color::rgb(0x22, 0x22, 0x22));
        assert_eq!(a.side_style(BorderSide::Left), BorderStyle::Dotted);
        assert_eq!(a.side_width(BorderSide::Top), 2.0);
        assert_eq!(a.side_color(BorderSide::Top), Color::rgb(0x11, 0x11, 0x11));
        assert_eq!(a.border_width, 4.0);
        assert_eq!(a.border_color, Color::rgb(0x22, 0x22, 0x22));

        assert_eq!(st(1).border_top_width, 5.0);
        assert_eq!(st(1).border_top_style, BorderStyle::Solid);
        assert_eq!(st(2).border_top_width, 5.0);
        assert_eq!(st(2).border_top_style, BorderStyle::Solid);
        assert_eq!(st(3).border_top_width, 0.0);
        assert_eq!(st(3).border_top_style, BorderStyle::None);
        assert_eq!(st(4).border_top_width, 0.0);
        assert_eq!(st(4).border_top_style, BorderStyle::None);
        assert_eq!(st(5).border_top_width, 0.0);
        assert_eq!(st(5).border_top_style, BorderStyle::Solid);
        assert_eq!(st(6).border_right_width, 0.0);
        assert_eq!(st(6).border_right_style, BorderStyle::None);
    }

    #[test]
    fn per_side_current_color_and_logical_borders() {
        let css = "\
            .a { color: #ff0000; border-top-color: currentColor; border-bottom-color: #00ff00; } \
            .b { border: 1px solid; color: #0000ff; } \
            .c { color: #abcdef; border-left-color: currentColor; } \
            .d { border-block-start: 2px solid #ff0000; border-inline-end-width: 5px; \
                 border-block-end-color: #00ff00; border-inline-start-style: solid; } \
            .e { border-block: 1px solid #111111; border-inline: 2px dashed #222222; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let st = |i: usize| compute_style(divs[i], &bs, sheets, 16.0, vp(), &anc);
        let a = st(0);
        assert_eq!(a.border_top_color, Color::rgb(255, 0, 0));
        assert_eq!(a.border_bottom_color, Color::rgb(0, 255, 0));
        assert_eq!(a.border_left_color, Color::BLACK);
        // All widths zero: aggregate reports the last-side color (left, default black).
        assert_eq!(a.border_color, Color::BLACK);

        let b = st(1);
        assert_eq!(b.color, Color::rgb(0, 0, 255));
        for side in BorderSide::all() {
            assert_eq!(b.side_color(side), Color::rgb(0, 0, 255));
            assert_eq!(b.side_width(side), 1.0);
        }

        let c = st(2);
        assert_eq!(c.border_left_color, Color::rgb(0xab, 0xcd, 0xef));
        assert_eq!(c.border_top_color, Color::BLACK);

        let d = st(3);
        assert_eq!(d.border_top_width, 2.0);
        assert_eq!(d.border_top_color, Color::rgb(255, 0, 0));
        assert_eq!(d.border_right_width, 5.0);
        assert_eq!(d.border_left_width, 3.0);
        assert_eq!(d.border_left_style, BorderStyle::Solid);
        assert_eq!(d.border_bottom_color, Color::rgb(0, 255, 0));
        assert_eq!(d.border_width, 5.0);

        let e = st(4);
        assert_eq!(e.border_top_width, 1.0);
        assert_eq!(e.border_bottom_width, 1.0);
        assert_eq!(e.border_top_color, Color::rgb(0x11, 0x11, 0x11));
        assert_eq!(e.border_left_width, 2.0);
        assert_eq!(e.border_right_width, 2.0);
        assert_eq!(e.border_left_color, Color::rgb(0x22, 0x22, 0x22));
        assert_eq!(e.border_left_style, BorderStyle::Dashed);
        assert_eq!(e.border_width, 2.0);
        assert_eq!(e.border_color, Color::rgb(0x22, 0x22, 0x22));
    }

    #[test]
    fn css_wide_keywords_for_per_side_borders() {
        let css = "\
            .p { border: 2px solid #112233; border-left: 4px dotted #445566; } \
            .inh { border: inherit; } \
            .inh-long { border-top-width: inherit; border-left-style: inherit; border-bottom-color: inherit; } \
            .ini { border: initial; border-top-style: initial; border-left-width: initial; border-bottom-color: initial; } \
            .uns { border: unset; border-top-width: unset; border-right-color: unset; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='p'><div class='inh'></div><div class='inh-long'></div>\
             <div class='ini'></div><div class='uns'></div></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let p = doc.find("div").unwrap();
        let ps = compute_style(p, &bs, sheets, 16.0, vp(), &[html_el, body]);
        assert_eq!(ps.border_left_width, 4.0);
        assert_eq!(ps.border_top_width, 2.0);
        assert_eq!(ps.border_width, 4.0);
        assert_eq!(ps.border_color, Color::rgb(0x44, 0x55, 0x66));
        let kids: Vec<_> = p.elements().collect();
        let anc = [html_el, body, p];
        let st = |i: usize| compute_style(kids[i], &ps, sheets, 16.0, vp(), &anc);
        let inh = st(0);
        assert_eq!(inh.border_top_width, 2.0);
        assert_eq!(inh.border_top_style, BorderStyle::Solid);
        assert_eq!(inh.border_left_width, 4.0);
        assert_eq!(inh.border_left_style, BorderStyle::Dotted);
        assert_eq!(inh.border_left_color, Color::rgb(0x44, 0x55, 0x66));
        assert_eq!(inh.border_width, 4.0);
        assert_eq!(inh.border_color, Color::rgb(0x44, 0x55, 0x66));

        let long = st(1);
        assert_eq!(long.border_top_width, 2.0);
        assert_eq!(long.border_left_style, BorderStyle::Dotted);
        assert_eq!(long.border_left_width, 3.0, "inherited style, default medium width");
        assert_eq!(long.border_bottom_color, Color::rgb(0x11, 0x22, 0x33));
        assert_eq!(long.border_top_color, Color::BLACK);

        let ini = st(2);
        for side in BorderSide::all() {
            assert_eq!(ini.side_width(side), 0.0);
            assert_eq!(ini.side_style(side), BorderStyle::None);
            assert_eq!(ini.side_color(side), Color::BLACK);
        }
        assert_eq!(ini.border_width, 0.0);
        assert_eq!(ini.border_color, Color::BLACK);

        let uns = st(3);
        assert_eq!(uns.border_width, 0.0);
        assert_eq!(uns.border_color, Color::BLACK);
        assert_eq!(uns.border_top_width, 0.0);
    }

    #[test]
    fn inline_and_important_per_side_borders() {
        let css = "\
            .a { border-top: 1px solid #111111 !important; border-bottom-color: #222222; } \
            .b { border-left: 2px solid #333333; } \
            .c { border-left: 2px solid #333333; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body>\
             <div class='a' style='border-top: 5px solid #ff0000; border-bottom-color: #00ff00; border-right-width: 3px'></div>\
             <div class='b' style='border-left: 4px solid #444444 !important'></div>\
             <div class='c' style='border-left-width: 5px'></div>\
             </body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let st = |i: usize| compute_style(divs[i], &bs, sheets, 16.0, vp(), &anc);
        let a = st(0);
        assert_eq!(a.border_top_width, 1.0, "author !important beats inline normal");
        assert_eq!(a.border_top_color, Color::rgb(0x11, 0x11, 0x11));
        assert_eq!(a.border_bottom_color, Color::rgb(0, 255, 0), "inline normal beats author");
        assert_eq!(a.border_right_width, 3.0);
        assert_eq!(a.border_right_color, Color::BLACK);
        assert_eq!(a.border_width, 3.0);
        assert_eq!(a.border_color, Color::BLACK);

        let b = st(1);
        assert_eq!(b.border_left_width, 4.0);
        assert_eq!(b.border_left_color, Color::rgb(0x44, 0x44, 0x44));
        assert_eq!(b.border_left_style, BorderStyle::Solid);

        let c = st(2);
        assert_eq!(c.border_left_width, 5.0);
        assert_eq!(c.border_left_color, Color::rgb(0x33, 0x33, 0x33));
    }

    #[test]
    fn border_zero_resets_all_sides_and_tie_order_prefers_bottom() {
        let css = "\
            .a { border: 2px solid #ff0000; border: 0; } \
            .b { border-width: 2px; border-style: solid; \
                 border-top-color: #ff0000; border-right-color: #00ff00; \
                 border-bottom-color: #0000ff; border-left-color: #ffff00; } \
            .c { border: solid; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='a'></div><div class='b'></div><div class='c'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let st = |i: usize| compute_style(divs[i], &bs, sheets, 16.0, vp(), &anc);
        let a = st(0);
        for side in BorderSide::all() {
            assert_eq!(a.side_width(side), 0.0);
        }
        assert_eq!(a.border_width, 0.0);
        let b = st(1);
        for side in BorderSide::all() {
            assert_eq!(b.side_width(side), 2.0);
        }
        assert_eq!(b.border_width, 2.0);
        assert_eq!(b.border_color, Color::rgb(0, 0, 255), "bottom wins width tie");
        let c = st(2);
        assert_eq!(c.border_width, 3.0);
        for side in BorderSide::all() {
            assert_eq!(c.side_width(side), 3.0);
            assert_eq!(c.side_style(side), BorderStyle::Solid);
        }
    }

    #[test]
    fn border_style_shorthand_four_values_and_color_shorthand() {
        let css = "\
            .a { border-width: 3px; border-style: solid none dashed hidden; } \
            .b { border-color: #ff0000 #00ff00 #0000ff #ffff00; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='a'></div><div class='b'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let a = compute_style(divs[0], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(a.side_style(BorderSide::Top), BorderStyle::Solid);
        assert_eq!(a.side_style(BorderSide::Right), BorderStyle::None);
        assert_eq!(a.side_style(BorderSide::Bottom), BorderStyle::Dashed);
        assert_eq!(a.side_style(BorderSide::Left), BorderStyle::Hidden);
        assert_eq!(a.side_width(BorderSide::Top), 3.0);
        assert_eq!(a.side_width(BorderSide::Right), 0.0);
        assert_eq!(a.side_width(BorderSide::Bottom), 3.0);
        assert_eq!(a.side_width(BorderSide::Left), 0.0);
        assert_eq!(a.border_width, 3.0);
        assert_eq!(a.border_color, Color::BLACK);

        let b = compute_style(divs[1], &bs, sheets, 16.0, vp(), &anc);
        assert_eq!(b.border_top_color, Color::rgb(255, 0, 0));
        assert_eq!(b.border_right_color, Color::rgb(0, 255, 0));
        assert_eq!(b.border_bottom_color, Color::rgb(0, 0, 255));
        assert_eq!(b.border_left_color, Color::rgb(255, 255, 0));
        assert_eq!(b.border_color, Color::rgb(255, 255, 0));
    }

    fn sheet_and_styles(css: &str, body_inner: &str) -> (StyleSheet, Vec<ComputedStyle>) {
        let sheet = parse_stylesheet(css);
        let markup = format!("<html><body>{body_inner}</body></html>");
        let doc = html::parse(&markup);
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let anc = [html_el, body];
        let styles = body
            .elements()
            .map(|el| compute_style(el, &bs, sheets, 16.0, vp(), &anc))
            .collect();
        (sheet, styles)
    }

    fn styles_for(css: &str, body_inner: &str) -> Vec<ComputedStyle> {
        sheet_and_styles(css, body_inner).1
    }

    /// Compute the first body element, then each of its direct element
    /// children using the actual parent computed style (inheritance chain).
    fn parent_and_child_styles(css: &str, body_inner: &str) -> Vec<ComputedStyle> {
        let sheet = parse_stylesheet(css);
        let markup = format!("<html><body>{body_inner}</body></html>");
        let doc = html::parse(&markup);
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let parent_el = body.elements().next().expect("parent element");
        let parent = compute_style(parent_el, &bs, sheets, 16.0, vp(), &[html_el, body]);
        let anc = [html_el, body, parent_el];
        let mut out = vec![parent.clone()];
        for child in parent_el.elements() {
            out.push(compute_style(child, &parent, sheets, 16.0, vp(), &anc));
        }
        out
    }

    #[test]
    fn flex_shorthand_keywords_and_numbers() {
        let css = "\
            .a { flex: none; } .b { flex: auto; } .c { flex: initial; } \
            .d { flex: 1; } .e { flex: 2 3; } .f { flex: 0 0 20%; } \
            .g { flex: 100px; } .h { flex: 1 1 0; } .i { flex: 2 10%; } \
            .j { flex: 3 auto; } .k { flex: 10px 2; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div><div class='i'></div>\
             <div class='j'></div><div class='k'></div>",
        );
        assert_eq!((st[0].flex_grow, st[0].flex_shrink, &st[0].flex_basis), (0.0, 0.0, &None));
        assert_eq!((st[1].flex_grow, st[1].flex_shrink, &st[1].flex_basis), (1.0, 1.0, &None));
        assert_eq!((st[2].flex_grow, st[2].flex_shrink, &st[2].flex_basis), (0.0, 1.0, &None));
        assert_eq!((st[3].flex_grow, st[3].flex_shrink), (1.0, 1.0));
        assert_eq!(st[3].flex_basis, Some(Length::Percent(0.0)));
        assert_eq!((st[4].flex_grow, st[4].flex_shrink), (2.0, 3.0));
        assert_eq!(st[4].flex_basis, Some(Length::Percent(0.0)));
        assert_eq!((st[5].flex_grow, st[5].flex_shrink), (0.0, 0.0));
        assert_eq!(st[5].flex_basis, Some(Length::Percent(20.0)));
        assert_eq!((st[6].flex_grow, st[6].flex_shrink), (1.0, 1.0));
        assert_eq!(st[6].flex_basis, Some(Length::Px(100.0)));
        assert_eq!((st[7].flex_grow, st[7].flex_shrink), (1.0, 1.0));
        assert_eq!(st[7].flex_basis, Some(Length::Px(0.0)));
        assert_eq!((st[8].flex_grow, st[8].flex_shrink), (2.0, 1.0));
        assert_eq!(st[8].flex_basis, Some(Length::Percent(10.0)));
        assert_eq!((st[9].flex_grow, st[9].flex_shrink, &st[9].flex_basis), (3.0, 1.0, &None));
        assert_eq!((st[10].flex_grow, st[10].flex_shrink), (2.0, 1.0));
        assert_eq!(st[10].flex_basis, Some(Length::Px(10.0)));
    }

    #[test]
    fn flex_shorthand_content_and_relative_basis_values() {
        let css = "\
            .a { flex: 1 content; } .b { flex: 1 2 max-content; } \
            .c { flex: 1 1 calc(10px + 2em); } .d { flex: 1 1 0%; } \
            .e { flex: 1 1 25vw; } .f { flex: content; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>",
        );
        assert_eq!((st[0].flex_grow, st[0].flex_shrink, &st[0].flex_basis), (1.0, 1.0, &None));
        assert_eq!((st[1].flex_grow, st[1].flex_shrink, &st[1].flex_basis), (1.0, 2.0, &None));
        assert_eq!((st[2].flex_grow, st[2].flex_shrink), (1.0, 1.0));
        assert!(matches!(st[2].flex_basis, Some(Length::Calc(_))), "{:?}", st[2].flex_basis);
        assert_eq!(st[3].flex_basis, Some(Length::Percent(0.0)));
        assert_eq!(st[4].flex_basis, Some(Length::Vw(25.0)));
        assert_eq!((st[5].flex_grow, st[5].flex_shrink, &st[5].flex_basis), (1.0, 1.0, &None));
    }

    #[test]
    fn flex_basis_longhand_and_keywords() {
        let css = "\
            .a { flex-basis: auto; } .b { flex-basis: content; } \
            .c { flex-basis: 12.5%; } .d { flex-basis: 3rem; } \
            .e { flex-basis: 0; } .f { flex-basis: min-content; } \
            .g { flex-basis: 50%; flex-basis: auto; } \
            .h { flex-basis: 50%; flex-basis: nope; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div>",
        );
        assert_eq!(st[0].flex_basis, None);
        assert_eq!(st[1].flex_basis, None);
        assert_eq!(st[2].flex_basis, Some(Length::Percent(12.5)));
        assert_eq!(st[3].flex_basis, Some(Length::Rem(3.0)));
        assert_eq!(st[4].flex_basis, Some(Length::Px(0.0)));
        assert_eq!(st[5].flex_basis, None);
        assert_eq!(st[6].flex_basis, None);
        assert_eq!(st[7].flex_basis, Some(Length::Percent(50.0)));
    }

    #[test]
    fn flex_wrap_longhand_values_and_invalid_ignored() {
        assert_eq!(FlexWrap::default(), FlexWrap::NoWrap);
        assert_eq!(ComputedStyle::initial().flex_wrap, FlexWrap::NoWrap);
        let css = "\
            .a { flex-wrap: wrap; } .b { flex-wrap: wrap-reverse; } \
            .c { flex-wrap: nowrap; } .d { flex-wrap: stray; } \
            .e { flex-wrap: wrap; flex-wrap: bogus; } \
            .f { flex-wrap: wrap; flex-wrap: nowrap; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>",
        );
        assert_eq!(st[0].flex_wrap, FlexWrap::Wrap);
        assert_eq!(st[1].flex_wrap, FlexWrap::WrapReverse);
        assert_eq!(st[2].flex_wrap, FlexWrap::NoWrap);
        assert_eq!(st[3].flex_wrap, FlexWrap::NoWrap);
        assert_eq!(st[4].flex_wrap, FlexWrap::Wrap);
        assert_eq!(st[5].flex_wrap, FlexWrap::NoWrap);
    }

    #[test]
    fn flex_flow_shorthand_resets_both_longhands() {
        let css = "\
            .a { flex-flow: row wrap; } \
            .b { flex-flow: column-reverse nowrap; } \
            .c { flex-flow: wrap column; } \
            .d { flex-flow: row-reverse; } \
            .e { flex-flow: wrap; } \
            .f { flex-direction: column; flex-wrap: wrap-reverse; flex-flow: row; } \
            .g { flex-direction: column; flex-wrap: wrap; flex-flow: row wrap wrap-reverse; } \
            .h { flex-direction: column; flex-flow: bogus; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div>",
        );
        assert_eq!((st[0].flex_direction, st[0].flex_wrap), (FlexDirection::Row, FlexWrap::Wrap));
        assert_eq!(
            (st[1].flex_direction, st[1].flex_wrap),
            (FlexDirection::ColumnReverse, FlexWrap::NoWrap)
        );
        assert_eq!((st[2].flex_direction, st[2].flex_wrap), (FlexDirection::Column, FlexWrap::Wrap));
        assert_eq!(
            (st[3].flex_direction, st[3].flex_wrap),
            (FlexDirection::RowReverse, FlexWrap::NoWrap)
        );
        assert_eq!((st[4].flex_direction, st[4].flex_wrap), (FlexDirection::Row, FlexWrap::Wrap));
        assert_eq!((st[5].flex_direction, st[5].flex_wrap), (FlexDirection::Row, FlexWrap::NoWrap));
        assert_eq!((st[6].flex_direction, st[6].flex_wrap), (FlexDirection::Column, FlexWrap::Wrap));
        assert_eq!((st[7].flex_direction, st[7].flex_wrap), (FlexDirection::Column, FlexWrap::NoWrap));
    }

    #[test]
    fn tachyons_flex_auto_none_wrap_class_combination() {
        let css = "\
            .flex { display: flex; } .flex-row { flex-direction: row; } \
            .flex-wrap { flex-wrap: wrap; } .items-center { align-items: center; } \
            .flex-auto { flex: 1 1 auto; min-width: 0; min-height: 0; } \
            .flex-none { flex: none; } .w-100 { width: 100%; } .w-auto-l { width: auto; }";
        let st = styles_for(
            css,
            "<div class='flex flex-row items-center flex-wrap'></div>\
             <div class='brand flex-auto w-100 w-auto-l'></div>\
             <div class='nav flex flex-none'></div>",
        );
        assert_eq!(st[0].display, Display::Flex);
        assert_eq!(st[0].flex_direction, FlexDirection::Row);
        assert_eq!(st[0].flex_wrap, FlexWrap::Wrap);
        assert_eq!(st[0].align_items, AlignItems::Center);

        assert_eq!(st[1].flex_grow, 1.0);
        assert_eq!(st[1].flex_shrink, 1.0);
        assert_eq!(st[1].flex_basis, None);
        assert_eq!(st[1].min_width, Some(Length::Px(0.0)));
        assert_eq!(st[1].min_height, Some(Length::Px(0.0)));
        assert_eq!(st[1].width, None, "w-auto-l after w-100 resets width");

        assert_eq!(st[2].display, Display::Flex);
        assert_eq!(st[2].flex_grow, 0.0);
        assert_eq!(st[2].flex_shrink, 0.0);
        assert_eq!(st[2].flex_basis, None);
    }

    #[test]
    fn invalid_flex_values_roll_back_previous_longhands() {
        let css = "\
            .a { flex: 1 2 20%; flex: 1 2 3 4; flex: -1; flex: auto auto; \
                 flex: 1px 2px; flex: 1 2 30% 40px; } \
            .b { flex-grow: 2; flex-grow: -1; flex-grow: nope; \
                 flex-shrink: 3; flex-shrink: -2; \
                 flex-basis: 10px; flex-basis: 50% 60%; flex-basis: bogus; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div>",
        );
        assert_eq!(st[0].flex_grow, 1.0);
        assert_eq!(st[0].flex_shrink, 2.0);
        assert_eq!(st[0].flex_basis, Some(Length::Percent(20.0)));
        assert_eq!(st[1].flex_grow, 2.0);
        assert_eq!(st[1].flex_shrink, 3.0);
        assert_eq!(st[1].flex_basis, Some(Length::Px(10.0)));
    }

    #[test]
    fn css_wide_keywords_for_flex_and_flex_flow() {
        let css = "\
            body { flex-grow: 2; flex-shrink: 3; flex-basis: 20%; flex-wrap: wrap; flex-direction: column; } \
            .inh { flex: inherit; flex-wrap: inherit; flex-flow: inherit; } \
            .ini { flex: 9 9 9px; flex: initial; flex-wrap: wrap-reverse; flex-wrap: initial; \
                   flex-flow: column wrap; flex-flow: initial; flex-basis: 5px; flex-basis: initial; } \
            .uns { flex: 9 9 9px; flex: unset; flex-wrap: wrap-reverse; flex-wrap: unset; \
                   flex-flow: column wrap; flex-flow: unset; flex-basis: 5px; flex-basis: unset; }";
        let st = styles_for(
            css,
            "<div class='inh'></div><div class='ini'></div><div class='uns'></div>",
        );
        assert_eq!(st[0].flex_grow, 2.0);
        assert_eq!(st[0].flex_shrink, 3.0);
        assert_eq!(st[0].flex_basis, Some(Length::Percent(20.0)));
        assert_eq!(st[0].flex_wrap, FlexWrap::Wrap);
        assert_eq!(st[0].flex_direction, FlexDirection::Column);
        for s in &st[1..] {
            assert_eq!(s.flex_grow, 0.0);
            assert_eq!(s.flex_shrink, 1.0);
            assert_eq!(s.flex_basis, None);
            assert_eq!(s.flex_wrap, FlexWrap::NoWrap);
            assert_eq!(s.flex_direction, FlexDirection::Row);
        }
    }

    #[test]
    fn flex_fields_are_not_inherited() {
        let css = "body { flex: 1 1 20%; flex-wrap: wrap; flex-direction: column; }";
        let st = styles_for(css, "<span class='c'>x</span>");
        assert_eq!(st[0].flex_grow, 0.0);
        assert_eq!(st[0].flex_shrink, 1.0);
        assert_eq!(st[0].flex_basis, None);
        assert_eq!(st[0].flex_wrap, FlexWrap::NoWrap);
        assert_eq!(st[0].flex_direction, FlexDirection::Row);
        assert_eq!(ComputedStyle::initial().flex_basis, None);
    }

    #[test]
    fn hidden_clip_rect_rule_marks_element_hidden() {
        let css = "\
            .hidden { border: 0; clip: rect(0 0 0 0); height: 1px; margin: -1px; \
                      overflow: hidden; padding: 0; position: absolute; width: 1px; } \
            .clip { position: fixed !important; _position: absolute !important; \
                    clip: rect(1px, 1px, 1px, 1px); } \
            .comma-zero { clip: rect(0, 0, 0, 0); } \
            .not-hidden { clip: rect(0, 100px, 50px, 0); } \
            .auto-clip { clip: auto; } \
            .bad-clip { clip: rect(0 0); } \
            .auto-parts { clip: rect(auto, 10px, 20px, auto); }";
        let st = styles_for(
            css,
            "<label class='hidden'>Language</label><div class='clip'></div>\
             <div class='comma-zero'></div><div class='not-hidden'></div>\
             <div class='auto-clip'></div><div class='bad-clip'></div>\
             <div class='auto-parts'></div>",
        );
        assert!(st[0].visibility_hidden, "rust-lang.org .hidden label is clipped away");
        assert_eq!(st[0].position, Position::Absolute);
        assert_eq!(st[0].width, Some(Length::Px(1.0)));
        assert_eq!(st[0].height, Some(Length::Px(1.0)));
        assert_eq!(st[0].margin_top, -1.0);
        assert_eq!(st[0].padding_left, 0.0);
        assert_eq!(st[0].border_width, 0.0);

        assert!(st[1].visibility_hidden, "Tachyons .clip is visually hidden");
        assert_eq!(st[1].position, Position::Fixed);
        assert!(st[2].visibility_hidden);
        assert!(!st[3].visibility_hidden, "non-empty clip rect stays visible");
        assert!(!st[4].visibility_hidden);
        assert!(!st[5].visibility_hidden, "malformed rect ignored");
        assert!(!st[6].visibility_hidden, "auto clip edges mean no clipping");
    }

    #[test]
    fn max_width_none_and_min_width_auto_reset_prior_values() {
        let css = "\
            .a { max-width: 20rem; max-width: none; min-width: 30px; min-width: auto; } \
            .b { max-height: 10rem; max-height: none; min-height: 2rem; min-height: auto; } \
            .c { min-width: 0; max-width: 0; } \
            .d { max-width: 20rem; max-width: 50%; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div><div class='d'></div>",
        );
        assert_eq!(st[0].max_width, None);
        assert_eq!(st[0].min_width, None);
        assert_eq!(st[1].max_height, None);
        assert_eq!(st[1].min_height, None);
        assert_eq!(st[2].min_width, Some(Length::Px(0.0)));
        assert_eq!(st[2].max_width, Some(Length::Px(0.0)));
        assert_eq!(st[3].max_width, Some(Length::Percent(50.0)));
    }

    #[test]
    fn flex_shorthand_resets_all_three_longhands() {
        let css = "\
            .a { flex-grow: 5; flex-shrink: 6; flex-basis: 30%; flex: 1; } \
            .b { flex-grow: 5; flex-shrink: 6; flex-basis: 30%; flex: none; } \
            .c { flex: 2 3 40%; flex: auto; } \
            .d { flex: 2 3 40%; flex: 4 content; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div><div class='d'></div>",
        );
        assert_eq!((st[0].flex_grow, st[0].flex_shrink), (1.0, 1.0));
        assert_eq!(st[0].flex_basis, Some(Length::Percent(0.0)));
        assert_eq!((st[1].flex_grow, st[1].flex_shrink, &st[1].flex_basis), (0.0, 0.0, &None));
        assert_eq!((st[2].flex_grow, st[2].flex_shrink, &st[2].flex_basis), (1.0, 1.0, &None));
        assert_eq!((st[3].flex_grow, st[3].flex_shrink, &st[3].flex_basis), (4.0, 1.0, &None));
    }

    #[test]
    fn parses_background_image_urls_layers_none_and_gradients() {
        let css = "\
            .a { background-image: url(hero.png); } \
            .b { background-image: url(\"https://cdn.example/x.png\"); } \
            .c { background-image: url( '/img/a b.png' ); } \
            .d { background-image: url(\"data:image/svg+xml;utf8,<svg>{}</svg>\"); } \
            .e { background-image: url(first.png), url(second.png); } \
            .f { background-image: linear-gradient(red, blue), url(layer.png); } \
            .g { background-image: url(then.png); background-image: none; } \
            .h { background-image: linear-gradient(red, blue); } \
            .i { background-image: url('x.png'); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div><div class='i'></div>",
        );
        assert_eq!(st[0].background_image_url.as_deref(), Some("hero.png"));
        assert!(st[0].background_gradient.is_none());
        assert_eq!(
            st[1].background_image_url.as_deref(),
            Some("https://cdn.example/x.png")
        );
        assert_eq!(st[2].background_image_url.as_deref(), Some("/img/a b.png"));
        assert_eq!(
            st[3].background_image_url.as_deref(),
            Some("data:image/svg+xml;utf8,<svg>{}</svg>")
        );
        assert_eq!(st[4].background_image_url.as_deref(), Some("first.png"));
        assert_eq!(st[5].background_image_url.as_deref(), Some("layer.png"));
        assert!(st[5].background_gradient.is_none());
        assert_eq!(st[6].background_image_url, None);
        assert!(st[6].background_gradient.is_none());
        assert_eq!(st[7].background_image_url, None);
        assert!(st[7].background_gradient.is_some());
        assert_eq!(st[8].background_image_url.as_deref(), Some("x.png"));
    }

    #[test]
    fn parses_background_size_and_repeat_values() {
        let css = "\
            .a { background-size: cover; background-repeat: no-repeat; } \
            .b { background-size: contain; background-repeat: repeat-x; } \
            .c { background-size: 24px 12px; background-repeat: repeat-y; } \
            .d { background-size: 2em 30px; background-repeat: space; } \
            .e { background-size: 50% 50%; background-repeat: round; } \
            .f { background-size: 20px; background-repeat: no-repeat repeat; } \
            .g { background-size: auto 25px; background-repeat: repeat no-repeat; } \
            .h { background-size: 100%; background-repeat: repeat; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div>",
        );
        assert_eq!(st[0].background_size, BackgroundSize::Cover);
        assert_eq!(st[0].background_repeat, BackgroundRepeat::NoRepeat);
        assert_eq!(st[1].background_size, BackgroundSize::Contain);
        assert_eq!(st[1].background_repeat, BackgroundRepeat::RepeatX);
        assert_eq!(st[2].background_size, BackgroundSize::Explicit(24.0, 12.0));
        assert_eq!(st[2].background_repeat, BackgroundRepeat::RepeatY);
        assert_eq!(st[3].background_size, BackgroundSize::Explicit(32.0, 30.0));
        assert_eq!(st[3].background_repeat, BackgroundRepeat::Repeat);
        assert_eq!(st[4].background_size, BackgroundSize::Percent(50.0, 50.0));
        assert_eq!(st[4].background_repeat, BackgroundRepeat::Repeat);
        assert_eq!(st[5].background_size, BackgroundSize::Explicit(20.0, 20.0));
        assert_eq!(st[5].background_repeat, BackgroundRepeat::RepeatY);
        assert_eq!(st[6].background_size, BackgroundSize::Auto);
        assert_eq!(st[6].background_repeat, BackgroundRepeat::RepeatX);
        assert_eq!(st[7].background_size, BackgroundSize::Percent(100.0, 100.0));
        assert_eq!(st[7].background_repeat, BackgroundRepeat::Repeat);
    }

    #[test]
    fn parses_background_position_values() {
        let css = "\
            .a { background-position: center; } \
            .b { background-position: right bottom; } \
            .c { background-position: top right; } \
            .d { background-position: 10px 20%; } \
            .e { background-position: right 12px; } \
            .f { background-position: top; } \
            .g { background-position: left top; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div>",
        );
        assert_eq!(
            st[0].background_position,
            (Length::Percent(50.0), Length::Percent(50.0))
        );
        assert_eq!(
            st[1].background_position,
            (Length::Percent(100.0), Length::Percent(100.0))
        );
        assert_eq!(
            st[2].background_position,
            (Length::Percent(100.0), Length::Px(0.0))
        );
        assert_eq!(
            st[3].background_position,
            (Length::Px(10.0), Length::Percent(20.0))
        );
        assert_eq!(
            st[4].background_position,
            (Length::Percent(100.0), Length::Px(12.0))
        );
        assert_eq!(
            st[5].background_position,
            (Length::Percent(50.0), Length::Px(0.0))
        );
        assert_eq!(
            st[6].background_position,
            (Length::Px(0.0), Length::Px(0.0))
        );
    }

    #[test]
    fn parses_background_shorthand_with_url_geometry_and_color() {
        let css = "\
            .a { background: #fff url(x.png) no-repeat center / cover; } \
            .b { background: url(y.png) 10px 20px/contain repeat-x #123456; } \
            .c { background: #eeeeee url('z z.png') top right / 30px 40px no-repeat; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>",
        );
        assert_eq!(st[0].background, Some(Color::WHITE));
        assert_eq!(st[0].background_image_url.as_deref(), Some("x.png"));
        assert_eq!(st[0].background_size, BackgroundSize::Cover);
        assert_eq!(st[0].background_repeat, BackgroundRepeat::NoRepeat);
        assert_eq!(
            st[0].background_position,
            (Length::Percent(50.0), Length::Percent(50.0))
        );
        assert!(st[0].background_gradient.is_none());

        assert_eq!(
            st[1].background,
            Some(Color::rgb(0x12, 0x34, 0x56))
        );
        assert_eq!(st[1].background_image_url.as_deref(), Some("y.png"));
        assert_eq!(st[1].background_size, BackgroundSize::Contain);
        assert_eq!(st[1].background_repeat, BackgroundRepeat::RepeatX);
        assert_eq!(
            st[1].background_position,
            (Length::Px(10.0), Length::Px(20.0))
        );

        assert_eq!(
            st[2].background,
            Some(Color::rgb(0xee, 0xee, 0xee))
        );
        assert_eq!(st[2].background_image_url.as_deref(), Some("z z.png"));
        assert_eq!(st[2].background_size, BackgroundSize::Explicit(30.0, 40.0));
        assert_eq!(st[2].background_repeat, BackgroundRepeat::NoRepeat);
        assert_eq!(
            st[2].background_position,
            (Length::Percent(100.0), Length::Px(0.0))
        );
    }

    #[test]
    fn background_shorthand_resets_omitted_longhands() {
        let css = "\
            .a { background-image: url(old.png); background-size: cover; \
                 background-repeat: no-repeat; background-position: right bottom; \
                 background: #00ff00; } \
            .b { background-color: #ff0000; background-image: url(old.png); \
                 background: linear-gradient(red, blue); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div>",
        );
        assert_eq!(st[0].background, Some(Color::rgb(0, 255, 0)));
        assert_eq!(st[0].background_image_url, None);
        assert!(st[0].background_gradient.is_none());
        assert_eq!(st[0].background_size, BackgroundSize::Auto);
        assert_eq!(st[0].background_repeat, BackgroundRepeat::Repeat);
        assert_eq!(
            st[0].background_position,
            (Length::Px(0.0), Length::Px(0.0))
        );

        assert_eq!(st[1].background, Some(Color::rgb(255, 0, 0)));
        assert!(st[1].background_gradient.is_some());
        assert_eq!(st[1].background_image_url, None);
        assert_eq!(st[1].background_size, BackgroundSize::Auto);
        assert_eq!(st[1].background_repeat, BackgroundRepeat::Repeat);
        assert_eq!(
            st[1].background_position,
            (Length::Px(0.0), Length::Px(0.0))
        );
    }

    #[test]
    fn background_wide_keywords_inherit_reset_and_do_not_leak() {
        let css = "\
            .parent { background: #112233 url(p.png) center/cover no-repeat; } \
            .a { background-image: initial; background-size: initial; \
                 background-repeat: initial; background-position: initial; } \
            .b { background: inherit; } \
            .c { background: unset; } \
            .plain { color: red; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='parent'><div class='a'></div><div class='b'></div>\
             <div class='c'></div><div class='plain'></div></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let parent_el = body.elements().next().unwrap();
        let parent = compute_style(parent_el, &bs, sheets, 16.0, vp(), &[html_el, body]);
        let children: Vec<_> = parent_el.elements().collect();
        let anc = [html_el, body, parent_el];
        let a = compute_style(children[0], &parent, sheets, 16.0, vp(), &anc);
        let b = compute_style(children[1], &parent, sheets, 16.0, vp(), &anc);
        let c = compute_style(children[2], &parent, sheets, 16.0, vp(), &anc);
        let plain = compute_style(children[3], &parent, sheets, 16.0, vp(), &anc);

        assert_eq!(parent.background, Some(Color::rgb(0x11, 0x22, 0x33)));
        assert_eq!(parent.background_image_url.as_deref(), Some("p.png"));
        assert_eq!(parent.background_size, BackgroundSize::Cover);
        assert_eq!(parent.background_repeat, BackgroundRepeat::NoRepeat);
        assert_eq!(
            parent.background_position,
            (Length::Percent(50.0), Length::Percent(50.0))
        );

        assert_eq!(a.background, None);
        assert_eq!(a.background_image_url, None);
        assert_eq!(a.background_size, BackgroundSize::Auto);
        assert_eq!(a.background_repeat, BackgroundRepeat::Repeat);
        assert_eq!(
            a.background_position,
            (Length::Px(0.0), Length::Px(0.0))
        );

        assert_eq!(b.background, Some(Color::rgb(0x11, 0x22, 0x33)));
        assert_eq!(b.background_image_url.as_deref(), Some("p.png"));
        assert_eq!(b.background_size, BackgroundSize::Cover);
        assert_eq!(b.background_repeat, BackgroundRepeat::NoRepeat);
        assert_eq!(
            b.background_position,
            (Length::Percent(50.0), Length::Percent(50.0))
        );

        assert_eq!(c.background, None);
        assert_eq!(c.background_image_url, None);
        assert_eq!(c.background_size, BackgroundSize::Auto);
        assert_eq!(c.background_repeat, BackgroundRepeat::Repeat);
        assert_eq!(
            c.background_position,
            (Length::Px(0.0), Length::Px(0.0))
        );
        assert_eq!(plain.background, None);
        assert_eq!(plain.background_image_url, None);
    }

    #[test]
    fn background_and_list_urls_expand_custom_properties() {
        let css = "\
            :root { --img: url(hero.png); --icon: icon.png; --pos: 50% 25%; } \
            .a { background-image: var(--img); } \
            .b { background-image: url(var(--icon)); } \
            .c { background: #000 var(--img) center/cover no-repeat; } \
            .d { background-position: var(--pos); } \
            .e { list-style-image: var(--img); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div>",
        );
        assert_eq!(st[0].background_image_url.as_deref(), Some("hero.png"));
        assert_eq!(st[1].background_image_url.as_deref(), Some("icon.png"));
        assert_eq!(st[2].background_image_url.as_deref(), Some("hero.png"));
        assert_eq!(st[2].background, Some(Color::BLACK));
        assert_eq!(st[2].background_size, BackgroundSize::Cover);
        assert_eq!(st[2].background_repeat, BackgroundRepeat::NoRepeat);
        assert_eq!(
            st[2].background_position,
            (Length::Percent(50.0), Length::Percent(50.0))
        );
        assert_eq!(
            st[3].background_position,
            (Length::Percent(50.0), Length::Percent(25.0))
        );
        assert_eq!(st[4].list_style_image.as_deref(), Some("hero.png"));
    }

    #[test]
    fn parses_list_style_image_and_shorthand_resets_it() {
        let css = "\
            .a { list-style-image: url(\"bullet.png\"); } \
            .b { list-style-image: url(one.png); list-style-image: none; } \
            .c { list-style-image: url(x.png); list-style: square inside; } \
            .d { list-style: url(dot.png) lower-roman; } \
            .e { list-style-image: url(e.png); list-style: none; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div>",
        );
        assert_eq!(st[0].list_style_image.as_deref(), Some("bullet.png"));
        assert_eq!(st[1].list_style_image, None);
        assert_eq!(st[2].list_style_image, None);
        assert_eq!(st[2].list_style_type, ListStyleType::Square);
        assert_eq!(st[3].list_style_image.as_deref(), Some("dot.png"));
        assert_eq!(st[3].list_style_type, ListStyleType::LowerRoman);
        assert_eq!(st[4].list_style_image, None);
        assert_eq!(st[4].list_style_type, ListStyleType::None);
    }

    #[test]
    fn background_gradient_shorthand_keeps_gradient_and_parses_geometry() {
        let css = "\
            .a { background: linear-gradient(red, blue) center / cover no-repeat; }";
        let st = styles_for(css, "<div class='a'></div>");
        assert_eq!(st[0].background, Some(Color::rgb(255, 0, 0)));
        assert!(st[0].background_gradient.is_some());
        assert_eq!(st[0].background_image_url, None);
        assert_eq!(st[0].background_size, BackgroundSize::Cover);
        assert_eq!(st[0].background_repeat, BackgroundRepeat::NoRepeat);
        assert_eq!(
            st[0].background_position,
            (Length::Percent(50.0), Length::Percent(50.0))
        );
    }

    #[test]
    fn overflow_longhands_shorthand_and_defaults() {
        let css = "\
            .a { overflow-x: hidden; overflow-y: scroll; } \
            .b { overflow: auto; } \
            .c { overflow: hidden visible; } \
            .d { overflow: clip scroll; } \
            .e { overflow: scroll; overflow-x: visible; } \
            .f { overflow: hidden auto; overflow-y: clip; } \
            .g { overflow: bogus; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div>",
        );
        assert_eq!((st[0].overflow_x, st[0].overflow_y), (Overflow::Hidden, Overflow::Scroll));
        assert_eq!((st[1].overflow_x, st[1].overflow_y), (Overflow::Auto, Overflow::Auto));
        assert_eq!((st[2].overflow_x, st[2].overflow_y), (Overflow::Hidden, Overflow::Visible));
        assert_eq!((st[3].overflow_x, st[3].overflow_y), (Overflow::Clip, Overflow::Scroll));
        assert_eq!((st[4].overflow_x, st[4].overflow_y), (Overflow::Visible, Overflow::Scroll));
        assert_eq!((st[5].overflow_x, st[5].overflow_y), (Overflow::Hidden, Overflow::Clip));
        assert_eq!((st[6].overflow_x, st[6].overflow_y), (Overflow::Visible, Overflow::Visible));
        let init = ComputedStyle::initial();
        assert_eq!((init.overflow_x, init.overflow_y), (Overflow::Visible, Overflow::Visible));
        assert_eq!(Overflow::default(), Overflow::Visible);
    }

    #[test]
    fn overflow_wide_keywords_and_non_inheritance() {
        let css = "\
            body { overflow: hidden scroll; } \
            .plain { color: red; } \
            .inh { overflow: inherit; } \
            .inix { overflow-x: inherit; overflow-y: initial; } \
            .uns { overflow-x: scroll; overflow-y: scroll; overflow: unset; } \
            .unx { overflow-x: scroll; overflow-y: auto; overflow-x: unset; }";
        let st = styles_for(
            css,
            "<div class='plain'></div><div class='inh'></div><div class='inix'></div>\
             <div class='uns'></div><div class='unx'></div>",
        );
        assert_eq!((st[0].overflow_x, st[0].overflow_y), (Overflow::Visible, Overflow::Visible));
        assert_eq!((st[1].overflow_x, st[1].overflow_y), (Overflow::Hidden, Overflow::Scroll));
        assert_eq!((st[2].overflow_x, st[2].overflow_y), (Overflow::Hidden, Overflow::Visible));
        assert_eq!((st[3].overflow_x, st[3].overflow_y), (Overflow::Visible, Overflow::Visible));
        assert_eq!((st[4].overflow_x, st[4].overflow_y), (Overflow::Visible, Overflow::Auto));
    }

    #[test]
    fn overflow_inline_important_and_var() {
        let css = "\
            :root { --ov: hidden; --ov2: auto; } \
            .a { overflow: var(--ov) var(--ov2); } \
            .b { overflow: hidden; } \
            .c { overflow: hidden !important; } \
            .d { overflow: hidden; } \
            .e { overflow: var(--missing, scroll); }";
        let st = styles_for(
            css,
            "<div class='a'></div>\
             <div class='b' style='overflow-x: auto;'></div>\
             <div class='c' style='overflow: scroll;'></div>\
             <div class='d' style='overflow-x: clip !important; overflow-y: visible;'></div>\
             <div class='e'></div>\
             <div class='f' style='overflow: var(--ov) var(--ov2);'></div>",
        );
        assert_eq!((st[0].overflow_x, st[0].overflow_y), (Overflow::Hidden, Overflow::Auto));
        assert_eq!((st[1].overflow_x, st[1].overflow_y), (Overflow::Auto, Overflow::Hidden));
        assert_eq!((st[2].overflow_x, st[2].overflow_y), (Overflow::Hidden, Overflow::Hidden));
        assert_eq!((st[3].overflow_x, st[3].overflow_y), (Overflow::Clip, Overflow::Visible));
        assert_eq!((st[4].overflow_x, st[4].overflow_y), (Overflow::Scroll, Overflow::Scroll));
        assert_eq!((st[5].overflow_x, st[5].overflow_y), (Overflow::Hidden, Overflow::Auto));
    }

    #[test]
    fn width_intrinsic_keywords_set_clear_and_fit_content_arg() {
        let css = "\
            .a { width: max-content; } \
            .b { width: min-content; } \
            .c { width: fit-content; } \
            .d { width: fit-content(50%); } \
            .e { width: fit-content(20rem); } \
            .f { width: 100px; width: min-content; } \
            .g { width: max-content; width: 50%; } \
            .h { width: min-content; width: auto; } \
            .i { width: max-content; width: calc(100% - 20px); } \
            .j { width: fit-content(bogus); width: min-content; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div><div class='i'></div>\
             <div class='j'></div>",
        );
        assert_eq!(st[0].width, None);
        assert_eq!(st[0].width_keyword, Some(IntrinsicSize::MaxContent));
        assert_eq!(st[1].width, None);
        assert_eq!(st[1].width_keyword, Some(IntrinsicSize::MinContent));
        assert_eq!(st[2].width_keyword, Some(IntrinsicSize::FitContent));
        assert_eq!(st[3].width_keyword, Some(IntrinsicSize::FitContent));
        assert_eq!(st[4].width_keyword, Some(IntrinsicSize::FitContent));
        assert_eq!(st[5].width, None);
        assert_eq!(st[5].width_keyword, Some(IntrinsicSize::MinContent));
        assert_eq!(st[6].width, Some(Length::Percent(50.0)));
        assert_eq!(st[6].width_keyword, None);
        assert_eq!(st[7].width, None);
        assert_eq!(st[7].width_keyword, None);
        assert!(matches!(st[8].width, Some(Length::Calc(_))));
        assert_eq!(st[8].width_keyword, None);
        assert_eq!(st[9].width, None);
        assert_eq!(st[9].width_keyword, Some(IntrinsicSize::MinContent));
        assert_eq!(ComputedStyle::initial().width_keyword, None);
    }

    #[test]
    fn min_and_max_width_keywords_and_resets() {
        let css = "\
            .a { min-width: min-content; max-width: max-content; } \
            .b { min-width: fit-content(10px); max-width: fit-content; } \
            .c { min-width: 20px; min-width: max-content; max-width: 100px; max-width: min-content; } \
            .d { min-width: min-content; min-width: auto; max-width: max-content; max-width: none; } \
            .e { min-width: max-content; min-width: 30%; max-width: min-content; max-width: 40px; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div>",
        );
        assert_eq!(st[0].min_width, None);
        assert_eq!(st[0].min_width_keyword, Some(IntrinsicSize::MinContent));
        assert_eq!(st[0].max_width, None);
        assert_eq!(st[0].max_width_keyword, Some(IntrinsicSize::MaxContent));
        assert_eq!(st[1].min_width_keyword, Some(IntrinsicSize::FitContent));
        assert_eq!(st[1].max_width_keyword, Some(IntrinsicSize::FitContent));
        assert_eq!(st[2].min_width, None);
        assert_eq!(st[2].min_width_keyword, Some(IntrinsicSize::MaxContent));
        assert_eq!(st[2].max_width, None);
        assert_eq!(st[2].max_width_keyword, Some(IntrinsicSize::MinContent));
        assert_eq!(st[3].min_width, None);
        assert_eq!(st[3].min_width_keyword, None);
        assert_eq!(st[3].max_width, None);
        assert_eq!(st[3].max_width_keyword, None);
        assert_eq!(st[4].min_width, Some(Length::Percent(30.0)));
        assert_eq!(st[4].min_width_keyword, None);
        assert_eq!(st[4].max_width, Some(Length::Px(40.0)));
        assert_eq!(st[4].max_width_keyword, None);
        let init = ComputedStyle::initial();
        assert_eq!((init.min_width_keyword, init.max_width_keyword), (None, None));
    }

    #[test]
    fn width_keyword_wide_keywords_and_non_inheritance() {
        let css = "\
            body { width: 120px; min-width: max-content; max-width: min-content; } \
            .plain { color: red; } \
            .inh { width: inherit; min-width: inherit; max-width: inherit; } \
            .ini { width: max-content; min-width: max-content; max-width: max-content; \
                   width: initial; min-width: initial; max-width: initial; } \
            .uns { width: max-content; min-width: max-content; max-width: max-content; \
                   width: unset; min-width: unset; max-width: unset; }";
        let st = styles_for(
            css,
            "<div class='plain'></div><div class='inh'></div>\
             <div class='ini'></div><div class='uns'></div>",
        );
        assert_eq!(st[0].width, None);
        assert_eq!((st[0].width_keyword, st[0].min_width_keyword, st[0].max_width_keyword), (None, None, None));
        assert_eq!(st[1].width, Some(Length::Px(120.0)));
        assert_eq!(st[1].width_keyword, None);
        assert_eq!(st[1].min_width, None);
        assert_eq!(st[1].min_width_keyword, Some(IntrinsicSize::MaxContent));
        assert_eq!(st[1].max_width, None);
        assert_eq!(st[1].max_width_keyword, Some(IntrinsicSize::MinContent));
        for s in &st[2..] {
            assert_eq!(s.width, None);
            assert_eq!(s.width_keyword, None);
            assert_eq!(s.min_width, None);
            assert_eq!(s.min_width_keyword, None);
            assert_eq!(s.max_width, None);
            assert_eq!(s.max_width_keyword, None);
        }
    }

    #[test]
    fn color_mix_defaults_transparent_and_normalization() {
        assert_eq!(
            parse_color("color-mix(in srgb, #ff0000 20%, transparent)"),
            Some(Color::rgba(255, 0, 0, 51))
        );
        assert_eq!(
            parse_color("color-mix(in srgb, #ff0000, #0000ff)"),
            Some(Color::rgb(128, 0, 128))
        );
        assert_eq!(
            parse_color("color-mix(in srgb, red 100%, blue)"),
            Some(Color::rgb(255, 0, 0))
        );
        assert_eq!(
            parse_color("color-mix(in srgb, red 0%, blue)"),
            Some(Color::rgb(0, 0, 255))
        );
        assert_eq!(
            parse_color("color-mix(in srgb, red 20%, blue)"),
            Some(Color::rgb(51, 0, 204))
        );
        assert_eq!(
            parse_color("color-mix(in srgb, red 25%, blue 75%)"),
            Some(Color::rgb(64, 0, 191))
        );
        // Sums below / above 100 normalize by the sum.
        assert_eq!(
            parse_color("color-mix(in srgb, red 20%, blue 20%)"),
            Some(Color::rgb(128, 0, 128))
        );
        assert_eq!(
            parse_color("color-mix(in srgb, red 80%, blue 80%)"),
            Some(Color::rgb(128, 0, 128))
        );
        // Clamped percentages.
        assert_eq!(
            parse_color("color-mix(in srgb, red 150%, blue -10%)"),
            Some(Color::rgb(255, 0, 0))
        );
        // Both zero is invalid; both transparent resolves to transparent.
        assert_eq!(parse_color("color-mix(in srgb, red 0%, blue 0%)"), None);
        assert_eq!(
            parse_color("color-mix(in srgb, transparent, transparent)"),
            Some(Color::TRANSPARENT)
        );
        assert_eq!(
            parse_color("color-mix(in srgb-linear, red, blue)"),
            Some(Color::rgb(128, 0, 128))
        );
    }

    #[test]
    fn color_mix_nested_functions_case_and_alpha() {
        assert_eq!(
            parse_color("COLOR-MIX(IN SRGB, RGB(255, 0, 0) 50%, RGB(0, 0, 255) 50%)"),
            Some(Color::rgb(128, 0, 128))
        );
        assert_eq!(
            parse_color("color-mix(in srgb, rgb(255 0 0) 25%, hsl(240, 100%, 50%) 75%)"),
            Some(Color::rgb(64, 0, 191))
        );
        assert_eq!(
            parse_color("color-mix(in srgb, rgb(255, 0, 0) 50%, rgba(0, 0, 255, 0.5) 50%)"),
            Some(Color::rgba(170, 0, 85, 192))
        );
        assert_eq!(
            parse_color("color-mix(in srgb, color-mix(in srgb, red, blue), white)"),
            Some(Color::rgb(192, 128, 192))
        );
        assert_eq!(
            parse_color("color-mix(in srgb, rgba(255, 0, 0, 0.5) 50%, transparent)"),
            Some(Color::rgba(255, 0, 0, 64))
        );
    }

    #[test]
    fn color_mix_malformed_values_are_rejected() {
        for bad in [
            "color-mix(in srgb, red)",
            "color-mix(in srgb, red, blue, green)",
            "color-mix(in bogus, red, blue)",
            "color-mix(in srgb, nope, blue)",
            "color-mix(in srgb, red 10, blue)",
            "color-mix(in srgb, red 10% extra, blue)",
            "color-mix(in srgb, red, blue,)",
            "color-mix(in srgb, red, rgb(1, 2, 3)",
            "color-mix(in srgb)",
            "color-mix(in, red, blue)",
            "color-mix(in srgb, red",
            "éééééé",
        ] {
            assert_eq!(parse_color(bad), None, "should reject {bad}");
        }
    }

    #[test]
    fn color_mix_in_color_background_and_border_properties() {
        let css = "\
            .a { color: color-mix(in srgb, #ff0000 20%, transparent); } \
            .b { color: color-mix(in srgb, #ff0000, #0000ff); } \
            .c { background-color: color-mix(in srgb, #ff0000 20%, transparent); } \
            .d { border-color: color-mix(in srgb, #ff0000, #0000ff); } \
            .e { border: 2px solid color-mix(in srgb, #00ff00 50%, transparent); } \
            .f { background: color-mix(in srgb, #ff0000, #0000ff) no-repeat center / cover; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g' style='color: color-mix(in srgb, #ff0000 20%, transparent)'></div>",
        );
        assert_eq!(st[0].color, Color::rgba(255, 0, 0, 51));
        assert_eq!(st[1].color, Color::rgb(128, 0, 128));
        assert_eq!(st[2].background, Some(Color::rgba(255, 0, 0, 51)));
        for side in BorderSide::all() {
            assert_eq!(st[3].side_color(side), Color::rgb(128, 0, 128));
            assert_eq!(st[4].side_color(side), Color::rgba(0, 255, 0, 128));
            assert_eq!(st[4].side_width(side), 2.0);
        }
        assert_eq!(st[5].background, Some(Color::rgb(128, 0, 128)));
        assert_eq!(st[5].background_repeat, BackgroundRepeat::NoRepeat);
        assert_eq!(st[5].background_size, BackgroundSize::Cover);
        assert_eq!(st[6].color, Color::rgba(255, 0, 0, 51));
    }

    #[test]
    fn color_mix_in_gradients() {
        let css = "\
            :root { --c: #0000ff; --mix: color-mix(in srgb, #ff0000 20%, transparent); } \
            .a { background-image: linear-gradient(90deg, color-mix(in srgb, #ff0000, #0000ff) 0%, transparent 100%); } \
            .b { background: linear-gradient(color-mix(in srgb, #ff0000 20%, transparent), color-mix(in srgb, var(--c), transparent)); } \
            .c { color: #ff0000; background-image: linear-gradient(90deg, color-mix(in srgb, currentColor 20%, transparent), #0000ff); } \
            .d { background-color: var(--mix); } \
            .e { background-image: linear-gradient(to right, color-mix(in srgb, var(--c) 50%, #00ff00) 25%, #ffffff); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div>",
        );
        let ga = st[0].background_gradient.as_ref().expect("gradient a");
        assert_eq!(ga.stops.len(), 2);
        assert_eq!(ga.stops[0].color, Color::rgb(128, 0, 128));
        assert_eq!(ga.stops[0].offset, 0.0);
        assert_eq!(ga.stops[1].color, Color::TRANSPARENT);
        assert_eq!(ga.stops[1].offset, 1.0);

        let gb = st[1].background_gradient.as_ref().expect("gradient b");
        assert_eq!(gb.stops[0].color, Color::rgba(255, 0, 0, 51));
        assert_eq!(gb.stops[1].color, Color::rgba(0, 0, 255, 128));
        assert_eq!(st[1].background, Some(Color::rgba(255, 0, 0, 51)));

        let gc = st[2].background_gradient.as_ref().expect("gradient c");
        assert_eq!(gc.stops[0].color, Color::rgba(255, 0, 0, 51));

        assert_eq!(st[3].background, Some(Color::rgba(255, 0, 0, 51)));

        let ge = st[4].background_gradient.as_ref().expect("gradient e");
        assert_eq!(ge.stops[0].color, Color::rgb(0, 128, 128));
        assert_eq!(ge.stops[0].offset, 0.25);
        assert_eq!(ge.stops[1].color, Color::WHITE);
    }

    #[test]
    fn color_mix_with_current_color_and_custom_properties() {
        let css = "\
            :root { --base: #ff0000; --mixed: color-mix(in srgb, var(--base) 20%, transparent); } \
            .a { color: #ff0000; color: color-mix(in srgb, currentColor 50%, #0000ff); } \
            .b { color: var(--mixed); } \
            .c { background: color-mix(in srgb, currentColor 50%, #0000ff); color: #00ff00; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>",
        );
        assert_eq!(st[0].color, Color::rgb(128, 0, 128));
        assert_eq!(st[1].color, Color::rgba(255, 0, 0, 51));
        // background uses the element's resolved color (green) for currentColor.
        assert_eq!(st[2].background, Some(Color::rgb(0, 128, 128)));
    }

    #[test]
    fn invalid_color_mix_declarations_preserve_previous_values() {
        let css = "\
            .a { color: #112233; color: color-mix(in srgb, red); \
                 background-color: #445566; background-color: color-mix(in srgb, nope, blue); \
                 border-color: #abcdef; border-color: color-mix(in srgb, red 10, blue); } \
            .b { color: #223344; color: color-mix(in srgb, red, blue, green); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div>",
        );
        assert_eq!(st[0].color, Color::rgb(0x11, 0x22, 0x33));
        assert_eq!(st[0].background, Some(Color::rgb(0x44, 0x55, 0x66)));
        for side in BorderSide::all() {
            assert_eq!(st[0].side_color(side), Color::rgb(0xab, 0xcd, 0xef));
        }
        assert_eq!(st[1].color, Color::rgb(0x22, 0x33, 0x44));
    }

    #[test]
    fn supports_conditions_and_important_for_overflow_and_width_keywords() {
        let css = "\
            @supports (overflow: hidden auto) { .sup { overflow: clip scroll; } } \
            @supports (width: fit-content(20em)) { .supw { width: max-content; } } \
            @supports (overflow: bogus) { .bad { overflow: hidden; } } \
            .b { width: max-content !important; } \
            .c { width: min-content; }";
        let st = styles_for(
            css,
            "<div class='sup'></div><div class='supw'></div><div class='bad'></div>\
             <div class='b' style='width: 10px;'></div>\
             <div class='c' style='width: fit-content(5px) !important;'></div>",
        );
        assert_eq!((st[0].overflow_x, st[0].overflow_y), (Overflow::Clip, Overflow::Scroll));
        assert_eq!(st[1].width_keyword, Some(IntrinsicSize::MaxContent));
        assert_eq!((st[2].overflow_x, st[2].overflow_y), (Overflow::Visible, Overflow::Visible));
        assert_eq!(st[3].width, None);
        assert_eq!(st[3].width_keyword, Some(IntrinsicSize::MaxContent));
        assert_eq!(st[4].width, None);
        assert_eq!(st[4].width_keyword, Some(IntrinsicSize::FitContent));
    }

    fn grid_minmax(min: GridTrack, max: GridTrack) -> GridTrack {
        GridTrack::MinMax(Box::new(min), Box::new(max))
    }

    #[test]
    fn display_grid_and_inline_grid() {
        let css = "\
            .a { display: grid; } \
            .b { display: inline-grid; } \
            .c { display: flex; } \
            .d { display: grid !important; } \
            .e { display: block; display: grid; } \
            .f { display: grid; display: inline-grid; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d' style='display: inline-grid;'></div>\
             <div class='e'></div>\
             <div class='f' style='display: block !important;'></div>",
        );
        assert_eq!(st[0].display, Display::Grid);
        assert_eq!(st[1].display, Display::InlineGrid);
        assert_eq!(st[2].display, Display::Flex);
        assert_eq!(st[3].display, Display::Grid, "author !important beats inline normal");
        assert_eq!(st[4].display, Display::Grid);
        assert_eq!(st[5].display, Display::Block, "inline !important beats author normal");
        assert!(!Display::Grid.is_inline_level());
        assert!(Display::InlineGrid.is_inline_level());
        assert!(!Display::Grid.is_table());
        assert!(!Display::InlineGrid.is_table());
        assert_eq!(ComputedStyle::initial().display, Display::Inline);
    }

    #[test]
    fn grid_template_columns_simple_tracks() {
        let css = "\
            .a { grid-template-columns: 100px 25% 2fr auto; } \
            .b { grid-template-columns: 0 1.5fr 50%; } \
            .c { grid-template-columns: 10em 2rem 12pt 10vw 10vh; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>",
        );
        assert_eq!(
            st[0].grid_template_columns,
            GridTemplate::Tracks(vec![
                GridTrack::Px(100.0),
                GridTrack::Percent(25.0),
                GridTrack::Fr(2.0),
                GridTrack::Auto,
            ])
        );
        assert_eq!(st[0].grid_template_rows, GridTemplate::None);
        assert_eq!(
            st[1].grid_template_columns,
            GridTemplate::Tracks(vec![
                GridTrack::Px(0.0),
                GridTrack::Fr(1.5),
                GridTrack::Percent(50.0),
            ])
        );
        assert_eq!(
            st[2].grid_template_columns,
            GridTemplate::Tracks(vec![
                GridTrack::Px(160.0),
                GridTrack::Px(32.0),
                GridTrack::Px(16.0),
                GridTrack::Px(100.0),
                GridTrack::Px(80.0),
            ])
        );
        let init = ComputedStyle::initial();
        assert_eq!(init.grid_template_columns, GridTemplate::None);
        assert_eq!(init.grid_template_rows, GridTemplate::None);
        assert_eq!(GridTemplate::default(), GridTemplate::None);
    }

    #[test]
    fn grid_template_calc_min_max_clamp_and_units() {
        let css = "\
            .a { grid-template-columns: calc(100px + 2rem) min(200px, 10vw) max(50px, 8vw) clamp(40px, 10vw, 90px); } \
            .b { grid-template-rows: 10vw 10vh 50%; }";
        let st = styles_for(css, "<div class='a'></div><div class='b'></div>");
        assert_eq!(
            st[0].grid_template_columns,
            GridTemplate::Tracks(vec![
                GridTrack::Px(132.0),
                GridTrack::Px(100.0),
                GridTrack::Px(80.0),
                GridTrack::Px(90.0),
            ])
        );
        assert_eq!(
            st[1].grid_template_rows,
            GridTemplate::Tracks(vec![
                GridTrack::Px(100.0),
                GridTrack::Px(80.0),
                GridTrack::Percent(50.0),
            ])
        );
    }

    #[test]
    fn grid_template_minmax_forms() {
        let css = "\
            .a { grid-template-columns: minmax(100px, 1fr) minmax(10%, 200px) minmax(auto, 50%) minmax(50px, auto); } \
            .b { grid-template-rows: minmax(minmax(10px, 20px), 1fr); }";
        let st = styles_for(css, "<div class='a'></div><div class='b'></div>");
        assert_eq!(
            st[0].grid_template_columns,
            GridTemplate::Tracks(vec![
                grid_minmax(GridTrack::Px(100.0), GridTrack::Fr(1.0)),
                grid_minmax(GridTrack::Percent(10.0), GridTrack::Px(200.0)),
                grid_minmax(GridTrack::Auto, GridTrack::Percent(50.0)),
                grid_minmax(GridTrack::Px(50.0), GridTrack::Auto),
            ])
        );
        assert_eq!(
            st[1].grid_template_rows,
            GridTemplate::Tracks(vec![grid_minmax(
                grid_minmax(GridTrack::Px(10.0), GridTrack::Px(20.0)),
                GridTrack::Fr(1.0),
            )])
        );
    }

    #[test]
    fn grid_template_repeat_integer_and_track_lists() {
        let css = "\
            .a { grid-template-columns: repeat(3, 1fr); } \
            .b { grid-template-columns: repeat(2, 100px 25% auto); } \
            .c { grid-template-rows: repeat(4, 20px); } \
            .d { grid-template-columns: repeat(2, minmax(10px, 1fr) auto); } \
            .e { grid-template-columns: \
                 repeat(2,\t50px 1fr); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div>",
        );
        assert_eq!(
            st[0].grid_template_columns,
            GridTemplate::Repeat(3, vec![GridTrack::Fr(1.0)])
        );
        assert_eq!(
            st[1].grid_template_columns,
            GridTemplate::Repeat(
                2,
                vec![
                    GridTrack::Px(100.0),
                    GridTrack::Percent(25.0),
                    GridTrack::Auto,
                ],
            )
        );
        assert_eq!(
            st[2].grid_template_rows,
            GridTemplate::Repeat(4, vec![GridTrack::Px(20.0)])
        );
        assert_eq!(
            st[3].grid_template_columns,
            GridTemplate::Repeat(
                2,
                vec![
                    grid_minmax(GridTrack::Px(10.0), GridTrack::Fr(1.0)),
                    GridTrack::Auto,
                ],
            )
        );
        assert_eq!(
            st[4].grid_template_columns,
            GridTemplate::Repeat(2, vec![GridTrack::Px(50.0), GridTrack::Fr(1.0)])
        );
    }

    #[test]
    fn grid_template_repeat_auto_fill_and_fit() {
        let css = "\
            .strip { display: grid; grid-template-columns: repeat(auto-fill, minmax(56px, 1fr)); gap: 5px; } \
            .fit { grid-template-columns: repeat(auto-fit, minmax(80px, 1fr)); } \
            .plain-fill { grid-template-columns: repeat(auto-fill, 100px); } \
            .plain-fit { grid-template-rows: repeat(auto-fit, 25%); } \
            .mixed-inner { grid-template-columns: repeat(auto-fill, 100px 1fr); } \
            .mixed-list { grid-template-columns: repeat(auto-fill, 100px) 1fr; }";
        let st = styles_for(
            css,
            "<div class='strip'></div><div class='fit'></div><div class='plain-fill'></div>\
             <div class='plain-fit'></div><div class='mixed-inner'></div><div class='mixed-list'></div>",
        );
        assert_eq!(st[0].display, Display::Grid);
        assert_eq!(
            st[0].grid_template_columns,
            GridTemplate::RepeatAutoFill(grid_minmax(GridTrack::Px(56.0), GridTrack::Fr(1.0)))
        );
        assert_eq!(st[0].row_gap, 5.0);
        assert_eq!(st[0].column_gap, 5.0);
        assert_eq!(
            st[1].grid_template_columns,
            GridTemplate::RepeatAutoFit(grid_minmax(GridTrack::Px(80.0), GridTrack::Fr(1.0)))
        );
        assert_eq!(
            st[2].grid_template_columns,
            GridTemplate::RepeatAutoFill(GridTrack::Px(100.0))
        );
        assert_eq!(
            st[3].grid_template_rows,
            GridTemplate::RepeatAutoFit(GridTrack::Percent(25.0))
        );
        assert_eq!(st[4].grid_template_columns, GridTemplate::None);
        assert_eq!(st[5].grid_template_columns, GridTemplate::None);
    }

    #[test]
    fn grid_template_none_reset_and_invalid_values_ignored() {
        let css = "\
            .a { grid-template-columns: 100px 1fr; grid-template-columns: none; } \
            .b { grid-template-columns: 100px; grid-template-columns: bogus; } \
            .c { grid-template-columns: 100px; grid-template-columns: 1fr; grid-template-columns: repeat(0, 1fr); } \
            .d { grid-template-columns: repeat(2, 1fr); grid-template-columns: repeat(2); } \
            .e { grid-template-rows: repeat(2, 1fr); grid-template-rows: repeat(2, repeat(3, 1fr)); } \
            .f { grid-template-rows: none; } \
            .g { grid-template-columns: fr; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div>",
        );
        assert_eq!(st[0].grid_template_columns, GridTemplate::None);
        assert_eq!(
            st[1].grid_template_columns,
            GridTemplate::Tracks(vec![GridTrack::Px(100.0)])
        );
        assert_eq!(
            st[2].grid_template_columns,
            GridTemplate::Tracks(vec![GridTrack::Fr(1.0)])
        );
        assert_eq!(
            st[3].grid_template_columns,
            GridTemplate::Repeat(2, vec![GridTrack::Fr(1.0)])
        );
        assert_eq!(
            st[4].grid_template_rows,
            GridTemplate::Repeat(2, vec![GridTrack::Fr(1.0)])
        );
        assert_eq!(st[5].grid_template_rows, GridTemplate::None);
        assert_eq!(st[6].grid_template_columns, GridTemplate::None);
    }

    #[test]
    fn grid_template_invalid_tracks_repeat_and_minmax() {
        let css = "\
            .a { grid-template-columns: 100px; grid-template-columns: -10px 1fr; } \
            .b { grid-template-columns: 100px; grid-template-columns: 50% -20%; } \
            .c { grid-template-columns: 100px; grid-template-columns: minmax(10px); } \
            .d { grid-template-columns: 100px; grid-template-columns: repeat(-1, 1fr); } \
            .e { grid-template-columns: 100px; grid-template-columns: repeat(1.5, 1fr); } \
            .f { grid-template-columns: 100px; grid-template-columns: repeat(auto-fill, 10px 20px); } \
            .g { grid-template-columns: 100px; grid-template-columns: repeat(auto-fill, 10px) 1fr; } \
            .h { grid-template-columns: 100px; grid-template-columns: repeat(2, repeat(3, 1fr)); } \
            .i { grid-template-columns: 100px; grid-template-columns: 1fr 20; } \
            .j { grid-template-columns: 100px; grid-template-columns: minmax(1fr, 2fr); } \
            .k { grid-template-columns: 100px; grid-template-columns: minmax(10px, 20px, 30px); } \
            .l { grid-template-columns: 100px; grid-template-columns: repeat(2, 10px); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div><div class='i'></div>\
             <div class='j'></div><div class='k'></div><div class='l'></div>",
        );
        for (i, s) in st[..11].iter().enumerate() {
            assert_eq!(
                s.grid_template_columns,
                GridTemplate::Tracks(vec![GridTrack::Px(100.0)]),
                "invalid declaration {i} must leave previous value"
            );
        }
        assert_eq!(
            st[11].grid_template_columns,
            GridTemplate::Repeat(2, vec![GridTrack::Px(10.0)])
        );
    }

    #[test]
    fn grid_template_wide_keywords_and_non_inheritance() {
        let css = "\
            body { grid-template-columns: 100px 1fr; grid-template-rows: repeat(2, 50%); } \
            .plain { color: red; } \
            .inh { grid-template-columns: inherit; grid-template-rows: inherit; } \
            .ini { grid-template-columns: 1fr; grid-template-rows: 50px; \
                   grid-template-columns: initial; grid-template-rows: initial; } \
            .uns { grid-template-columns: 1fr; grid-template-rows: 50px; \
                   grid-template-columns: unset; grid-template-rows: unset; }";
        let st = styles_for(
            css,
            "<div class='plain'></div><div class='inh'></div>\
             <div class='ini'></div><div class='uns'></div>",
        );
        assert_eq!(st[0].grid_template_columns, GridTemplate::None);
        assert_eq!(st[0].grid_template_rows, GridTemplate::None);
        assert_eq!(
            st[1].grid_template_columns,
            GridTemplate::Tracks(vec![GridTrack::Px(100.0), GridTrack::Fr(1.0)])
        );
        assert_eq!(
            st[1].grid_template_rows,
            GridTemplate::Repeat(2, vec![GridTrack::Percent(50.0)])
        );
        for s in &st[2..] {
            assert_eq!(s.grid_template_columns, GridTemplate::None);
            assert_eq!(s.grid_template_rows, GridTemplate::None);
        }
    }

    #[test]
    fn grid_template_rows_and_columns_are_independent() {
        let css = "\
            .a { display: grid; grid-template-columns: 100px 1fr; grid-template-rows: repeat(3, auto); } \
            .b { display: grid; grid-template-rows: 25% 75%; } \
            .c { display: grid; grid-template-columns: none; grid-template-rows: none; } \
            .d { display: inline-grid; grid-template-columns: minmax(0, 1fr); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div><div class='d'></div>",
        );
        assert_eq!(st[0].display, Display::Grid);
        assert_eq!(
            st[0].grid_template_columns,
            GridTemplate::Tracks(vec![GridTrack::Px(100.0), GridTrack::Fr(1.0)])
        );
        assert_eq!(
            st[0].grid_template_rows,
            GridTemplate::Repeat(3, vec![GridTrack::Auto])
        );
        assert_eq!(st[1].grid_template_columns, GridTemplate::None);
        assert_eq!(
            st[1].grid_template_rows,
            GridTemplate::Tracks(vec![GridTrack::Percent(25.0), GridTrack::Percent(75.0)])
        );
        assert_eq!(st[2].grid_template_columns, GridTemplate::None);
        assert_eq!(st[2].grid_template_rows, GridTemplate::None);
        assert_eq!(st[3].display, Display::InlineGrid);
        assert_eq!(
            st[3].grid_template_columns,
            GridTemplate::Tracks(vec![grid_minmax(GridTrack::Px(0.0), GridTrack::Fr(1.0))])
        );
    }

    #[test]
    fn grid_gap_uses_row_and_column_gap_fields() {
        let css = "\
            .a { display: grid; gap: 5px; } \
            .b { display: inline-grid; gap: 10px 20px; } \
            .c { display: grid; row-gap: 1rem; column-gap: 2rem; } \
            .d { display: grid; gap: 8px; gap: 4px 6px; } \
            .e { display: grid; gap: 10px; row-gap: 3px; } \
            .f { display: grid; gap: 10px 20px; gap: 12px; } \
            .g { display: grid; gap: 1rem 2rem; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div>",
        );
        let gaps: Vec<(f32, f32)> = st
            .iter()
            .map(|s| (s.row_gap, s.column_gap))
            .collect();
        assert_eq!(
            gaps,
            vec![
                (5.0, 5.0),
                (10.0, 20.0),
                (16.0, 32.0),
                (4.0, 6.0),
                (3.0, 10.0),
                (12.0, 12.0),
                (16.0, 32.0),
            ]
        );
    }

    #[test]
    fn grid_template_inline_important_and_var() {
        let css = "\
            :root { --cols: repeat(3, 1fr); --gap: 7px; --suppressed: 50px; } \
            .a { grid-template-columns: var(--cols); display: grid; gap: var(--gap); } \
            .b { grid-template-columns: 100px !important; display: grid; } \
            .c { grid-template-columns: 100px; display: grid; } \
            .d { grid-template-rows: var(--missing, 40px 80px); }";
        let st = styles_for(
            css,
            "<div class='a'></div>\
             <div class='b' style='grid-template-columns: 200px 1fr;'></div>\
             <div class='c' style='grid-template-columns: 200px 1fr !important; display: inline-grid;'></div>\
             <div class='d' style='grid-template-columns: repeat(2, 25%) !important;'></div>\
             <div class='e' style='grid-template-columns: repeat(2, 15vw); gap: 6px 8px;'></div>",
        );
        assert_eq!(st[0].display, Display::Grid);
        assert_eq!(
            st[0].grid_template_columns,
            GridTemplate::Repeat(3, vec![GridTrack::Fr(1.0)])
        );
        assert_eq!((st[0].row_gap, st[0].column_gap), (7.0, 7.0));
        assert_eq!(
            st[1].grid_template_columns,
            GridTemplate::Tracks(vec![GridTrack::Px(100.0)]),
            "author !important beats inline normal"
        );
        assert_eq!(
            st[2].grid_template_columns,
            GridTemplate::Tracks(vec![GridTrack::Px(200.0), GridTrack::Fr(1.0)]),
            "inline !important beats author normal"
        );
        assert_eq!(st[2].display, Display::InlineGrid);
        assert_eq!(st[3].display, Display::Block);
        assert_eq!(
            st[3].grid_template_rows,
            GridTemplate::Tracks(vec![GridTrack::Px(40.0), GridTrack::Px(80.0)])
        );
        assert_eq!(
            st[3].grid_template_columns,
            GridTemplate::Repeat(2, vec![GridTrack::Percent(25.0)])
        );
        assert_eq!(
            st[4].grid_template_columns,
            GridTemplate::Repeat(2, vec![GridTrack::Px(150.0)])
        );
        assert_eq!((st[4].row_gap, st[4].column_gap), (6.0, 8.0));
    }

    #[test]
    fn grid_template_at_supports_conditions() {
        let css = "\
            @supports (display: grid) { .a { color: #111111; } } \
            @supports (display: inline-grid) { .b { color: #222222; } } \
            @supports (grid-template-columns: repeat(auto-fill, minmax(56px, 1fr))) { .c { color: #333333; } } \
            @supports (grid-template-rows: 1fr 2fr) { .d { color: #444444; } } \
            @supports (grid-template-columns: bogus) { .e { color: #555555; } } \
            @supports not (grid-template-columns: repeat(3, 1fr)) { .f { color: #666666; } }";
        let sheet = parse_stylesheet(css);
        let classes: Vec<String> = sheet
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes.join("."))
            .collect();
        assert_eq!(classes, vec!["a", "b", "c", "d"]);
    }

    #[test]
    fn pattern_strip_grid_rule() {
        let css = "\
            .pattern-strip { display: grid; grid-template-columns: repeat(auto-fill, minmax(56px, 1fr)); gap: 5px; }";
        let cells: String = (0..28).map(|_| "<div class='pat-cell'></div>").collect();
        let markup = format!("<div class='pattern-strip'>{cells}</div>");
        let st = styles_for(css, &markup);
        assert_eq!(st.len(), 1, "pattern-strip is the direct body child");
        let strip = &st[0];
        assert_eq!(strip.display, Display::Grid);
        assert_eq!(
            strip.grid_template_columns,
            GridTemplate::RepeatAutoFill(grid_minmax(GridTrack::Px(56.0), GridTrack::Fr(1.0)))
        );
        assert_eq!(strip.grid_template_rows, GridTemplate::None);
        assert_eq!((strip.row_gap, strip.column_gap), (5.0, 5.0));
        assert_eq!(strip.grid_template_columns.clone(), GridTemplate::RepeatAutoFill(grid_minmax(GridTrack::Px(56.0), GridTrack::Fr(1.0))));
    }

    #[test]
    fn grid_template_case_whitespace_and_fraction_forms() {
        let css = "\
            .a { grid-template-columns: .5fr 2FR 0fr; } \
            .b { grid-template-columns: \
                 repeat( 2 ,\tMINMAX( 40PX , 2.5FR ) 10% ); }";
        let st = styles_for(css, "<div class='a'></div><div class='b'></div>");
        assert_eq!(
            st[0].grid_template_columns,
            GridTemplate::Tracks(vec![
                GridTrack::Fr(0.5),
                GridTrack::Fr(2.0),
                GridTrack::Fr(0.0),
            ])
        );
        assert_eq!(
            st[1].grid_template_columns,
            GridTemplate::Repeat(
                2,
                vec![
                    grid_minmax(GridTrack::Px(40.0), GridTrack::Fr(2.5)),
                    GridTrack::Percent(10.0),
                ],
            )
        );
    }

    #[test]
    fn opacity_and_transform_parse_and_reset() {
        let css = "\
            .a { opacity: .5; transform: translate(10px, 20%) translateX(5px) translateY(-10%) scale(2) rotate(90deg); } \
            .b { opacity: 50%; transform: translateY(24px); } \
            .c { opacity: 2; transform: rotate(0.5turn) scaleX(1.5); } \
            .d { opacity: -1; transform: translate(20px) rotate(1rad); } \
            .e { opacity: 0.3; opacity: bogus; transform: rotate(45deg); transform: bogus; } \
            .f { opacity: .9; transform: rotate(10deg); transform: none; opacity: 90%; } \
            .g { transform: translate(10px 20px) rotate(100grad); } \
            .h { opacity: .4; transform: scale(2, 3); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div>",
        );
        assert!((st[0].opacity - 0.5).abs() < 1e-6);
        assert_eq!(
            st[0].transform,
            Transform2D {
                translate_x_px: 15.0,
                translate_y_px: 0.0,
                translate_x_pct: 0.0,
                translate_y_pct: 10.0,
                scale: 2.0,
                rotate_deg: 90.0,
            }
        );
        assert!((st[1].opacity - 0.5).abs() < 1e-6);
        assert_eq!(st[1].transform.translate_y_px, 24.0);
        assert_eq!(st[2].opacity, 1.0);
        assert_eq!(st[2].transform.rotate_deg, 180.0);
        assert_eq!(st[2].transform.scale, 1.5);
        assert_eq!(st[3].opacity, 0.0);
        assert_eq!(st[3].transform.translate_x_px, 20.0);
        assert!((st[3].transform.rotate_deg - 57.29578).abs() < 0.01);
        assert!((st[4].opacity - 0.3).abs() < 1e-6);
        assert_eq!(st[4].transform.rotate_deg, 45.0);
        assert_eq!(st[4].transform.translate_x_px, 0.0);
        assert!((st[5].opacity - 0.9).abs() < 1e-6);
        assert_eq!(st[5].transform, Transform2D::default());
        assert_eq!(st[6].transform.translate_x_px, 10.0);
        assert_eq!(st[6].transform.translate_y_px, 20.0);
        assert_eq!(st[6].transform.rotate_deg, 90.0);
        assert_eq!(st[7].transform.scale, 2.0);
        let init = ComputedStyle::initial();
        assert_eq!(init.opacity, 1.0);
        assert_eq!(init.transform, Transform2D::default());
        assert_eq!(Transform2D::default().scale, 1.0);
    }

    #[test]
    fn transform_unsupported_functions_adjacency_and_invalid_values() {
        let css = "\
            .a { transform: skew(10deg) rotate(45deg) matrix(1, 0, 0, 1, 0, 0); } \
            .b { transform: translateY(10px)scale(2); } \
            .c { transform: translate(10px); transform: translate(10px,); } \
            .d { transform: translate(10px); transform: translate(10px) bogus; } \
            .e { transform: translateX(10px) scaleX(2) scaleY(3); } \
            .f { transform: skew(10deg); } \
            .g { transform: translateY(5px); transform: none; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div>",
        );
        assert_eq!(st[0].transform.rotate_deg, 45.0);
        assert_eq!(st[0].transform.scale, 1.0);
        assert_eq!(st[1].transform.translate_y_px, 10.0);
        assert_eq!(st[1].transform.scale, 2.0);
        assert_eq!(st[2].transform.translate_x_px, 10.0);
        assert_eq!(st[3].transform.translate_x_px, 10.0);
        assert_eq!(st[4].transform.translate_x_px, 10.0);
        assert_eq!(st[4].transform.scale, 6.0);
        assert_eq!(st[5].transform, Transform2D::default());
        assert_eq!(st[6].transform, Transform2D::default());
    }

    #[test]
    fn keyframes_from_to_percent_and_comma_selectors() {
        let css = "\
            @keyframes bob { \
              from { opacity: 0; transform: translateY(0); color: red; } \
              50% { opacity: 0.5; background: blue; } \
              0%, 100% { transform: translateY(-10px) scale(1.2); } \
              to { transform: translateY(0); } \
            } \
            @keyframes multi { 0%, 50% { opacity: 1 } 100% { opacity: 0 } }";
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.keyframes.len(), 2);
        let bob = &sheet.keyframes[0];
        assert_eq!(bob.name, "bob");
        assert_eq!(bob.frames.len(), 5);
        assert_eq!(bob.frames[0].offset, 0.0);
        assert_eq!(bob.frames[0].props.opacity, Some(0.0));
        assert_eq!(bob.frames[0].props.transform, Some(Transform2D::default()));
        assert_eq!(bob.frames[1].offset, 0.5);
        assert_eq!(bob.frames[1].props.opacity, Some(0.5));
        assert_eq!(bob.frames[1].props.transform, None, "background ignored");
        assert_eq!(bob.frames[2].offset, 0.0);
        assert_eq!(bob.frames[3].offset, 1.0);
        assert_eq!(
            bob.frames[2].props.transform.as_ref().unwrap().translate_y_px,
            -10.0
        );
        assert_eq!(bob.frames[2].props.transform.as_ref().unwrap().scale, 1.2);
        assert_eq!(bob.frames[4].offset, 1.0);
        assert_eq!(
            bob.frames[4].props.transform.unwrap().translate_y_px,
            0.0
        );
        let multi = &sheet.keyframes[1];
        assert_eq!(multi.name, "multi");
        assert_eq!(multi.frames.len(), 3);
        assert_eq!(
            multi.frames.iter().map(|f| f.offset).collect::<Vec<_>>(),
            vec![0.0, 0.5, 1.0]
        );
    }

    #[test]
    fn keyframes_malformed_and_name_validation() {
        let css = "\
            @keyframes none { from { opacity: 0 } } \
            @keyframes 123bad { from { opacity: 0 } } \
            @keyframes good { \
              bogus { opacity: 0 } \
              50% { opacity: bogus } \
              100% { opacity: 1; transform: rotate(45deg) } \
            } \
            @keyframes partial { 10%, bogus, 200% { opacity: .5 } } \
            @keyframes baddecl { from { color: red } to { opacity: 1 } }";
        let sheet = parse_stylesheet(css);
        let names: Vec<&str> = sheet.keyframes.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(names, vec!["good", "partial", "baddecl"]);
        let good = &sheet.keyframes[0];
        assert_eq!(good.frames.len(), 2);
        assert_eq!(good.frames[0].offset, 0.5);
        assert_eq!(good.frames[0].props.opacity, None);
        assert_eq!(good.frames[0].props.transform, None);
        assert_eq!(good.frames[1].offset, 1.0);
        assert_eq!(good.frames[1].props.opacity, Some(1.0));
        assert_eq!(
            good.frames[1].props.transform.unwrap().rotate_deg,
            45.0
        );
        let partial = &sheet.keyframes[1];
        assert_eq!(
            partial.frames.iter().map(|f| f.offset).collect::<Vec<_>>(),
            vec![0.1, 1.0]
        );
        let baddecl = &sheet.keyframes[2];
        assert_eq!(baddecl.frames.len(), 2);
        assert_eq!(baddecl.frames[0].props.opacity, None);
        assert_eq!(baddecl.frames[1].props.opacity, Some(1.0));
    }

    #[test]
    fn keyframes_last_rule_wins_and_missing_name_ignored() {
        let css = "\
            @keyframes fade { from { opacity: 0 } to { opacity: 0.2 } } \
            @keyframes fade { from { opacity: 0.8 } to { opacity: 1 } } \
            .box { opacity: 0.5; animation: fade 1s linear; } \
            .gone { opacity: 0.5; animation: ghost 1s linear; }";
        let (sheet, st) = sheet_and_styles(css, "<div class='box'></div><div class='gone'></div>");
        let (o0, _) = animated_style_at(&st[0], std::slice::from_ref(&sheet), 0.0);
        let (o5, _) = animated_style_at(&st[0], std::slice::from_ref(&sheet), 500.0);
        let (o1, _) = animated_style_at(&st[0], std::slice::from_ref(&sheet), 1000.0);
        assert!((o0 - 0.8).abs() < 1e-5, "last duplicate keyframes wins: {o0}");
        assert!((o5 - 0.9).abs() < 1e-5, "{o5}");
        assert!((o1 - 0.5).abs() < 1e-5, "no fill after end returns base: {o1}");
        let (og, _) = animated_style_at(&st[1], std::slice::from_ref(&sheet), 500.0);
        assert!((og - 0.5).abs() < 1e-5);

        // Earlier sheet rule loses to later sheet rule with the same name.
        let mut old = StyleSheet::default();
        old.keyframes.push(KeyframesRule {
            name: "fade".to_string(),
            frames: vec![Keyframe {
                offset: 0.0,
                props: KeyframeProps {
                    opacity: Some(0.0),
                    transform: None,
                    stroke_dashoffset: None,
                    r: None,
                    background_pos_x_pct: None,
                    background_pos_y_pct: None,
                },
            }],
        });
        let sheets = [old, sheet];
        let (from_later, _) = animated_style_at(&st[0], &sheets, 0.0);
        assert!((from_later - 0.8).abs() < 1e-5, "{from_later}");
    }

    #[test]
    fn animation_longhands_parse_lists_and_cycling() {
        let css = "\
            .a { \
              animation-name: fade, slide; \
              animation-duration: 1s, 1500ms; \
              animation-delay: 0s, -200ms; \
              animation-iteration-count: 2, infinite; \
              animation-direction: alternate, reverse; \
              animation-fill-mode: both, forwards; \
              animation-timing-function: ease-in, cubic-bezier(.1, .2, .3, .4); \
            } \
            .b { animation-name: a, b; animation-duration: 2s; } \
            .c { animation-duration: 1s; animation-name: x; } \
            .d { animation-duration: -1s; animation-name: keep; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div><div class='d'></div>",
        );
        let a = &st[0].animations;
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].name, "fade");
        assert!((a[0].duration_ms - 1000.0).abs() < 0.01);
        assert_eq!(a[0].delay_ms, 0.0);
        assert_eq!(a[0].iteration_count, 2.0);
        assert_eq!(a[0].direction, AnimationDirection::Alternate);
        assert_eq!(a[0].fill_mode, AnimationFill::Both);
        assert_eq!(a[0].timing, TimingFunction::EaseIn);
        assert_eq!(a[1].name, "slide");
        assert!((a[1].duration_ms - 1500.0).abs() < 0.01);
        assert_eq!(a[1].delay_ms, -200.0);
        assert!(a[1].iteration_count.is_infinite());
        assert_eq!(a[1].direction, AnimationDirection::Reverse);
        assert_eq!(a[1].fill_mode, AnimationFill::Forwards);
        assert_eq!(a[1].timing, TimingFunction::CubicBezier(0.1, 0.2, 0.3, 0.4));

        assert_eq!(st[1].animations.len(), 2);
        assert_eq!(st[1].animations[0].name, "a");
        assert_eq!(st[1].animations[1].name, "b");
        assert!((st[1].animations[0].duration_ms - 2000.0).abs() < 0.01);
        assert!((st[1].animations[1].duration_ms - 2000.0).abs() < 0.01, "duration list cycles");
        assert_eq!(st[2].animations.len(), 1);
        assert_eq!(st[2].animations[0].name, "x");
        assert!((st[2].animations[0].duration_ms - 1000.0).abs() < 0.01);
        assert_eq!(st[3].animations.len(), 1);
        assert_eq!(st[3].animations[0].name, "keep");
        assert_eq!(st[3].animations[0].duration_ms, 0.0);
        assert!(ComputedStyle::initial().animations.is_empty());
    }

    #[test]
    fn animation_shorthand_variants_and_custom_rules() {
        let css = "\
            @keyframes cardrise { from { opacity: 0; transform: translateY(24px) } to { opacity: 1; transform: translateY(0) } } \
            @keyframes gradientshift { from { opacity: .8 } to { opacity: 1 } } \
            @keyframes flicker { 0%, 100% { opacity: .9 } 50% { opacity: .4 } } \
            @keyframes scroll-left { from { transform: translateX(0) } to { transform: translateX(-50%) } } \
            .card { opacity: 0; transform: translateY(24px); animation: cardrise .7s cubic-bezier(.22,1,.36,1) forwards; } \
            .h1 { animation: gradientshift 6s ease-in-out infinite, flicker 9s linear infinite; } \
            .marquee-track { animation: scroll-left 22s linear infinite; } \
            .ordered { animation: 2s ease-in-out 300ms infinite alternate both fade; } \
            .ms { animation: slide 500ms -100ms linear 2 reverse forwards; } \
            .none { animation: none; }";
        let st = styles_for(
            css,
            "<div class='card'></div><div class='h1'></div><div class='marquee-track'></div>\
             <div class='ordered'></div><div class='ms'></div><div class='none'></div>",
        );
        assert_eq!(st[0].opacity, 0.0);
        assert_eq!(st[0].transform.translate_y_px, 24.0);
        assert_eq!(st[0].animations.len(), 1);
        let card = &st[0].animations[0];
        assert_eq!(card.name, "cardrise");
        assert!((card.duration_ms - 700.0).abs() < 0.01);
        assert_eq!(card.delay_ms, 0.0);
        assert_eq!(card.iteration_count, 1.0);
        assert_eq!(card.direction, AnimationDirection::Normal);
        assert_eq!(card.fill_mode, AnimationFill::Forwards);
        assert_eq!(card.timing, TimingFunction::CubicBezier(0.22, 1.0, 0.36, 1.0));

        assert_eq!(st[1].animations.len(), 2);
        assert_eq!(st[1].animations[0].name, "gradientshift");
        assert!((st[1].animations[0].duration_ms - 6000.0).abs() < 0.01);
        assert_eq!(st[1].animations[0].timing, TimingFunction::EaseInOut);
        assert!(st[1].animations[0].iteration_count.is_infinite());
        assert_eq!(st[1].animations[1].name, "flicker");
        assert!((st[1].animations[1].duration_ms - 9000.0).abs() < 0.01);
        assert_eq!(st[1].animations[1].timing, TimingFunction::Linear);

        let marquee = &st[2].animations[0];
        assert_eq!(marquee.name, "scroll-left");
        assert!((marquee.duration_ms - 22000.0).abs() < 0.01);
        assert!(marquee.iteration_count.is_infinite());

        let ordered = &st[3].animations[0];
        assert_eq!(ordered.name, "fade");
        assert!((ordered.duration_ms - 2000.0).abs() < 0.01);
        assert!((ordered.delay_ms - 300.0).abs() < 0.01);
        assert!(ordered.iteration_count.is_infinite());
        assert_eq!(ordered.direction, AnimationDirection::Alternate);
        assert_eq!(ordered.fill_mode, AnimationFill::Both);
        assert_eq!(ordered.timing, TimingFunction::EaseInOut);

        let ms = &st[4].animations[0];
        assert_eq!(ms.name, "slide");
        assert!((ms.duration_ms - 500.0).abs() < 0.01);
        assert_eq!(ms.delay_ms, -100.0);
        assert_eq!(ms.iteration_count, 2.0);
        assert_eq!(ms.direction, AnimationDirection::Reverse);
        assert_eq!(ms.fill_mode, AnimationFill::Forwards);
        assert_eq!(ms.timing, TimingFunction::Linear);

        assert_eq!(st[5].animations.len(), 1);
        assert_eq!(st[5].animations[0].name, "none");
    }

    #[test]
    fn animation_inline_important_var_and_shorthand_reset() {
        let css = "\
            :root { --anim: fade 2s linear; --dur: 3s; } \
            .a { animation-name: old; animation-duration: 9s; animation: var(--anim); } \
            .b { animation: fade 1s linear !important; } \
            .c { animation: fade 2s linear; } \
            .d { opacity: .4; transform: translateY(10px); animation: fade 1s linear; } \
            .v { animation-name: fade; animation-duration: var(--dur); }";
        let st = styles_for(
            css,
            "<div class='a'></div>\
             <div class='b' style='animation: fade 5s linear;'></div>\
             <div class='c' style='animation: fade 3s linear !important;'></div>\
             <div class='d' style='opacity: .9 !important; transform: translateX(5px) !important; animation: fade 3s linear !important;'></div>\
             <div class='v'></div>",
        );
        assert_eq!(st[0].animations.len(), 1);
        assert_eq!(st[0].animations[0].name, "fade");
        assert!((st[0].animations[0].duration_ms - 2000.0).abs() < 0.01);
        assert_eq!(st[0].animations[0].timing, TimingFunction::Linear);
        assert!((st[1].animations[0].duration_ms - 1000.0).abs() < 0.01);
        assert!((st[2].animations[0].duration_ms - 3000.0).abs() < 0.01);
        assert!((st[3].opacity - 0.9).abs() < 1e-6);
        assert_eq!(st[3].transform.translate_x_px, 5.0);
        assert!((st[3].animations[0].duration_ms - 3000.0).abs() < 0.01);
        assert_eq!(st[4].animations.len(), 1);
        assert_eq!(st[4].animations[0].name, "fade");
        assert!((st[4].animations[0].duration_ms - 3000.0).abs() < 0.01);
    }

    #[test]
    fn opacity_transform_animation_wide_keywords_and_non_inheritance() {
        let css = "\
            body { opacity: .5; transform: translateX(20px); animation: fade 4s linear; } \
            .plain { color: red; } \
            .inh { opacity: inherit; transform: inherit; animation: inherit; } \
            .ini { opacity: .2; transform: rotate(10deg); animation: fade 1s; \
                   opacity: initial; transform: initial; animation: initial; } \
            .uns { opacity: .2; transform: rotate(10deg); animation: fade 1s; \
                   opacity: unset; transform: unset; animation: unset; } \
            .nameonly { animation-duration: 2s; animation-name: fade; animation-name: initial; }";
        let st = styles_for(
            css,
            "<div class='plain'></div><div class='inh'></div><div class='ini'></div>\
             <div class='uns'></div><div class='nameonly'></div>",
        );
        assert_eq!(st[0].opacity, 1.0);
        assert_eq!(st[0].transform, Transform2D::default());
        assert!(st[0].animations.is_empty());
        assert!((st[1].opacity - 0.5).abs() < 1e-6);
        assert_eq!(st[1].transform.translate_x_px, 20.0);
        assert_eq!(st[1].animations.len(), 1);
        assert_eq!(st[1].animations[0].name, "fade");
        assert!((st[1].animations[0].duration_ms - 4000.0).abs() < 0.01);
        for s in &st[2..4] {
            assert_eq!(s.opacity, 1.0);
            assert_eq!(s.transform, Transform2D::default());
            assert!(s.animations.is_empty());
        }
        assert_eq!(st[4].animations.len(), 1);
        assert_eq!(st[4].animations[0].name, "none");
        assert!((st[4].animations[0].duration_ms - 2000.0).abs() < 0.01);
    }

    #[test]
    fn animated_style_linear_translate_and_opacity_fade() {
        let css = "\
            @keyframes move { from { opacity: 0; transform: translateX(0) } to { opacity: 1; transform: translateX(100px) } } \
            .box { opacity: .2; transform: translateY(10px); animation: move 1s linear; }";
        let (sheet, st) = sheet_and_styles(css, "<div class='box'></div>");
        let sheets = std::slice::from_ref(&sheet);
        let (o, t) = animated_style_at(&st[0], sheets, 0.0);
        assert!(o.abs() < 1e-5);
        assert_eq!(t.translate_x_px, 0.0);
        assert_eq!(t.translate_y_px, 0.0, "declared keyframe transform replaces base");
        let (o, t) = animated_style_at(&st[0], sheets, 500.0);
        assert!((o - 0.5).abs() < 1e-5);
        assert!((t.translate_x_px - 50.0).abs() < 1e-4);
        let (o, t) = animated_style_at(&st[0], sheets, 999.0);
        assert!((o - 0.999).abs() < 1e-4);
        assert!((t.translate_x_px - 99.9).abs() < 0.05);
        let (o, t) = animated_style_at(&st[0], sheets, 1000.0);
        assert!((o - 0.2).abs() < 1e-5, "no fill after end returns base opacity");
        assert_eq!(t.translate_y_px, 10.0, "base transform restored");
    }

    #[test]
    fn animated_style_implicit_endpoints_and_property_isolation() {
        let css = "\
            @keyframes slide { to { transform: translateX(-50%) } } \
            @keyframes fadeonly { from { opacity: 0 } to { opacity: 1 } } \
            .a { opacity: .8; transform: translateY(24px); animation: slide 1s linear; } \
            .b { opacity: .8; transform: translateY(24px); animation: fadeonly 1s linear; }";
        let (sheet, st) = sheet_and_styles(css, "<div class='a'></div><div class='b'></div>");
        let sheets = std::slice::from_ref(&sheet);
        let (_, t) = animated_style_at(&st[0], sheets, 0.0);
        assert_eq!(t.translate_x_pct, 0.0);
        assert_eq!(t.translate_y_px, 24.0);
        let (_, t) = animated_style_at(&st[0], sheets, 500.0);
        assert!((t.translate_x_pct + 25.0).abs() < 1e-4);
        assert!((t.translate_y_px - 12.0).abs() < 1e-4);
        let (_, t) = animated_style_at(&st[0], sheets, 999.0);
        assert!((t.translate_x_pct + 49.95).abs() < 0.01);
        assert!(t.translate_y_px.abs() < 0.05);
        let (_, t) = animated_style_at(&st[0], sheets, 1000.0);
        assert_eq!(t.translate_y_px, 24.0);

        let (o, t) = animated_style_at(&st[1], sheets, 500.0);
        assert!((o - 0.5).abs() < 1e-5);
        assert_eq!(t, st[1].transform, "opacity-only keyframes leave transform at base");
        let (o, t) = animated_style_at(&st[1], sheets, 0.0);
        assert!(o.abs() < 1e-5);
        assert_eq!(t, st[1].transform);
    }

    #[test]
    fn animated_style_delay_and_fill_modes() {
        let css = "\
            @keyframes fade { from { opacity: 0 } to { opacity: 1 } } \
            .none { opacity: .7; animation: fade 1s linear 500ms; } \
            .back { opacity: .7; animation: fade 1s linear 500ms backwards; } \
            .forw { opacity: .7; animation: fade 1s linear 500ms forwards; } \
            .both { opacity: .7; animation: fade 1s linear 500ms both; } \
            .neg { opacity: .7; animation: fade 1s linear -250ms; }";
        let (sheet, st) = sheet_and_styles(
            css,
            "<div class='none'></div><div class='back'></div><div class='forw'></div>\
             <div class='both'></div><div class='neg'></div>",
        );
        let sheets = std::slice::from_ref(&sheet);
        let sample = |i: usize, t: f32| animated_style_at(&st[i], sheets, t).0;

        // Before delay (t=250).
        assert!((sample(0, 250.0) - 0.7).abs() < 1e-5);
        assert!(sample(1, 250.0).abs() < 1e-5);
        assert!((sample(2, 250.0) - 0.7).abs() < 1e-5);
        assert!(sample(3, 250.0).abs() < 1e-5);
        // Active: at delay (0), mid (.5).
        for i in 0..4 {
            assert!(sample(i, 500.0).abs() < 1e-5, "index {i}");
            assert!((sample(i, 1000.0) - 0.5).abs() < 1e-5, "index {i}");
        }
        // After end (t=1500).
        assert!((sample(0, 1500.0) - 0.7).abs() < 1e-5);
        assert!((sample(1, 1500.0) - 0.7).abs() < 1e-5);
        assert!((sample(2, 1500.0) - 1.0).abs() < 1e-5);
        assert!((sample(3, 1500.0) - 1.0).abs() < 1e-5);
        // Negative delay starts already 250ms in.
        assert!((sample(4, 0.0) - 0.25).abs() < 1e-5);
        assert!((sample(4, 749.0) - 0.999).abs() < 1e-4);
        assert!((sample(4, 750.0) - 0.7).abs() < 1e-5, "no fill after end returns base");
        assert!((sample(4, 800.0) - 0.7).abs() < 1e-5, "no fill after end returns base");
    }

    #[test]
    fn animated_style_infinite_marquee_wraps() {
        let css = "\
            @keyframes scroll-left { from { transform: translateX(0) } to { transform: translateX(-50%) } } \
            .marquee-track { transform: translateX(10px); animation: scroll-left 22s linear infinite; }";
        let (sheet, st) = sheet_and_styles(css, "<div class='marquee-track'></div>");
        let sheets = std::slice::from_ref(&sheet);
        let (_, t0) = animated_style_at(&st[0], sheets, 0.0);
        assert_eq!(t0.translate_x_pct, 0.0);
        let (_, t11) = animated_style_at(&st[0], sheets, 11000.0);
        assert!((t11.translate_x_pct + 25.0).abs() < 1e-4);
        let (_, t33) = animated_style_at(&st[0], sheets, 33000.0);
        assert!((t33.translate_x_pct + 25.0).abs() < 1e-4);
        let (_, t44) = animated_style_at(&st[0], sheets, 44000.0);
        assert!(t44.translate_x_pct.abs() < 1e-3, "wraps at 44s: {}", t44.translate_x_pct);
        let (_, t55) = animated_style_at(&st[0], sheets, 55000.0);
        assert!((t55.translate_x_pct + 25.0).abs() < 1e-4);
    }

    #[test]
    fn animated_style_alternate_and_reverse_directions() {
        let css = "\
            @keyframes move { from { transform: translateX(0) } to { transform: translateX(100px) } } \
            .alt { animation: move 1s linear 2 alternate; } \
            .rev { animation: move 1s linear; animation-direction: reverse; } \
            .altrev { animation: move 1s linear 2 alternate-reverse; } \
            .altforw { animation: move 1s linear 2 alternate forwards; }";
        let (sheet, st) = sheet_and_styles(
            css,
            "<div class='alt'></div><div class='rev'></div><div class='altrev'></div><div class='altforw'></div>",
        );
        let sheets = std::slice::from_ref(&sheet);
        let x = |i: usize, t: f32| animated_style_at(&st[i], sheets, t).1.translate_x_px;

        assert!((x(0, 250.0) - 25.0).abs() < 1e-4);
        assert!((x(0, 1250.0) - 75.0).abs() < 1e-4);
        assert!((x(0, 1750.0) - 25.0).abs() < 1e-4);

        assert!((x(1, 250.0) - 75.0).abs() < 1e-4);
        assert!((x(1, 750.0) - 25.0).abs() < 1e-4);

        assert!((x(2, 250.0) - 75.0).abs() < 1e-4);
        assert!((x(2, 1250.0) - 25.0).abs() < 1e-4);

        // Final iteration (index 1) is reversed under alternate.
        assert!((x(3, 2000.0) - 0.0).abs() < 1e-4);
        assert!((x(3, 3000.0) - 0.0).abs() < 1e-4);
    }

    #[test]
    fn animated_style_cubic_bezier_and_step_timing() {
        assert!((timing_sample(TimingFunction::Linear, 0.5) - 0.5).abs() < 1e-6);
        assert_eq!(timing_sample(TimingFunction::StepEnd, 0.99), 0.0);
        assert_eq!(timing_sample(TimingFunction::StepEnd, 1.0), 1.0);
        assert_eq!(timing_sample(TimingFunction::StepStart, 0.0), 1.0);
        assert_eq!(timing_sample(TimingFunction::StepEnd, 0.0), 0.0);
        let cb = TimingFunction::CubicBezier(0.22, 1.0, 0.36, 1.0);
        assert_eq!(timing_sample(cb, 0.0), 0.0);
        assert_eq!(timing_sample(cb, 1.0), 1.0);
        let mid = timing_sample(cb, 0.5);
        assert!(mid > 0.5 && mid < 1.0, "cubic-bezier midpoint {mid}");
        let mut prev = 0.0;
        for step in 0..=20 {
            let v = timing_sample(cb, step as f32 / 20.0);
            assert!(v >= prev - 1e-5, "monotonic at {step}: {v} < {prev}");
            prev = v;
        }

        let css = "\
            @keyframes grow { from { transform: translateX(0) } to { transform: translateX(100px) } } \
            @keyframes blink { from { opacity: 0 } to { opacity: 1 } } \
            .ease { animation: grow 1s cubic-bezier(.22,1,.36,1); } \
            .stepend { animation: blink 1s step-end forwards; } \
            .stepstart { animation: blink 1s step-start forwards; } \
            .stepper { animation: blink 1s steps(1, end) forwards; }";
        let (sheet, st) = sheet_and_styles(
            css,
            "<div class='ease'></div><div class='stepend'></div>\
             <div class='stepstart'></div><div class='stepper'></div>",
        );
        let sheets = std::slice::from_ref(&sheet);
        let ex = |t: f32| animated_style_at(&st[0], sheets, t).1.translate_x_px;
        assert_eq!(ex(0.0), 0.0);
        let e250 = ex(250.0);
        let e500 = ex(500.0);
        let e750 = ex(750.0);
        assert!(e250 > 0.0 && e250 < e500, "{e250} {e500}");
        assert!(e500 > 50.0 && e750 > e500 && e750 <= 100.0, "{e500} {e750}");
        assert_eq!(ex(1000.0), 0.0, "no fill returns base identity");

        let o = |i: usize, t: f32| animated_style_at(&st[i], sheets, t).0;
        assert_eq!(o(1, 0.0), 0.0);
        assert_eq!(o(1, 500.0), 0.0);
        assert_eq!(o(1, 1000.0), 1.0);
        assert_eq!(o(1, 1500.0), 1.0);
        assert_eq!(o(2, 0.0), 1.0);
        assert_eq!(o(2, 500.0), 1.0);
        assert_eq!(o(3, 500.0), 0.0);
        assert_eq!(o(3, 1000.0), 1.0);
    }

    #[test]
    fn animated_style_multiple_animations_override_and_missing_rule() {
        let css = "\
            @keyframes fade { from { opacity: 0 } to { opacity: 1 } } \
            @keyframes slide { from { transform: translateX(0) } to { transform: translateX(100px) } } \
            @keyframes pulse { from { opacity: .2 } to { opacity: .4 } } \
            .mix { opacity: .9; transform: translateY(7px); \
                   animation: fade 1s linear, slide 1s linear, pulse 1s linear, ghost 1s linear; } \
            .revorder { animation: pulse 1s linear, fade 1s linear; } \
            .missingonly { opacity: .4; transform: translateY(3px); animation: ghost 1s linear; }";
        let (sheet, st) = sheet_and_styles(
            css,
            "<div class='mix'></div><div class='revorder'></div><div class='missingonly'></div>",
        );
        let sheets = std::slice::from_ref(&sheet);
        let (o, t) = animated_style_at(&st[0], sheets, 500.0);
        assert!((o - 0.3).abs() < 1e-4, "later pulse animation overrides opacity: {o}");
        assert!((t.translate_x_px - 50.0).abs() < 1e-4);
        assert_eq!(t.translate_y_px, 0.0);
        let (o0, t0) = animated_style_at(&st[0], sheets, 0.0);
        assert!((o0 - 0.2).abs() < 1e-4);
        assert_eq!(t0.translate_x_px, 0.0);
        let (ob, tb) = animated_style_at(&st[0], sheets, 1000.0);
        assert!((ob - 0.9).abs() < 1e-5);
        assert_eq!(tb.translate_y_px, 7.0);

        let (o_rev, _) = animated_style_at(&st[1], sheets, 500.0);
        assert!((o_rev - 0.5).abs() < 1e-4, "later fade wins: {o_rev}");
        let (o_missing, t_missing) = animated_style_at(&st[2], sheets, 500.0);
        assert!((o_missing - 0.4).abs() < 1e-5);
        assert_eq!(t_missing.translate_y_px, 3.0);
    }

    #[test]
    fn animation_properties_at_supports_conditions() {
        let css = "\
            @supports (transform: rotate(45deg)) and (opacity: 50%) { .a { opacity: .5; } } \
            @supports (animation: fade 2s linear) { .b { opacity: .5; } } \
            @supports (animation-duration: nope) { .c { opacity: .5; } } \
            @supports (animation-timing-function: cubic-bezier(.22,1,.36,1)) { .d { opacity: .5; } } \
            @supports (transform: bogus) { .e { opacity: .5; } }";
        let sheet = parse_stylesheet(css);
        let classes: Vec<String> = sheet
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes.join("."))
            .collect();
        assert_eq!(classes, vec!["a", "b", "d"]);
    }

    #[test]
    fn parses_radial_gradient_variants_and_rejects_malformed() {
        let g = parse_gradient("radial-gradient(circle, red, blue)").unwrap();
        assert_eq!(g.angle_deg, 180.0);
        assert_eq!(
            g.kind,
            GradientKind::Radial(RadialSpec {
                circle: true,
                extent: RadialExtent::FarthestCorner,
                center_x_pct: 50.0,
                center_y_pct: 50.0,
            })
        );
        assert_eq!(g.stops.len(), 2);
        assert_eq!(g.stops[0].color, Color::rgb(255, 0, 0));
        assert_eq!(g.stops[1].color, Color::rgb(0, 0, 255));
        assert_eq!((g.stops[0].offset, g.stops[1].offset), (0.0, 1.0));
        assert_eq!(g.stops[0].px, None);

        let ellipse =
            parse_gradient("radial-gradient(ellipse at 30% 40%, red, blue)").unwrap();
        assert_eq!(
            ellipse.kind,
            GradientKind::Radial(RadialSpec {
                circle: false,
                extent: RadialExtent::FarthestCorner,
                center_x_pct: 30.0,
                center_y_pct: 40.0,
            })
        );
        let closest =
            parse_gradient("radial-gradient(closest-side at 25% 75%, #fff, #000)").unwrap();
        assert_eq!(
            closest.kind,
            GradientKind::Radial(RadialSpec {
                circle: false,
                extent: RadialExtent::ClosestSide,
                center_x_pct: 25.0,
                center_y_pct: 75.0,
            })
        );
        let ordered =
            parse_gradient("radial-gradient(farthest-corner circle at center, red, blue)").unwrap();
        assert_eq!(
            ordered.kind,
            GradientKind::Radial(RadialSpec {
                circle: true,
                extent: RadialExtent::FarthestCorner,
                center_x_pct: 50.0,
                center_y_pct: 50.0,
            })
        );
        let rev_order =
            parse_gradient("radial-gradient(closest-side ellipse, red, blue)").unwrap();
        assert_eq!(
            rev_order.kind,
            GradientKind::Radial(RadialSpec {
                circle: false,
                extent: RadialExtent::ClosestSide,
                center_x_pct: 50.0,
                center_y_pct: 50.0,
            })
        );

        let explicit_circle =
            parse_gradient("radial-gradient(circle 50px at 10% 20%, red, blue)").unwrap();
        assert_eq!(
            explicit_circle.kind,
            GradientKind::Radial(RadialSpec {
                circle: true,
                extent: RadialExtent::ExplicitPx(50.0, 50.0),
                center_x_pct: 10.0,
                center_y_pct: 20.0,
            })
        );
        let explicit_ellipse =
            parse_gradient("radial-gradient(ellipse 100px 50px at 20% 30%, red, blue)").unwrap();
        assert_eq!(
            explicit_ellipse.kind,
            GradientKind::Radial(RadialSpec {
                circle: false,
                extent: RadialExtent::ExplicitPx(100.0, 50.0),
                center_x_pct: 20.0,
                center_y_pct: 30.0,
            })
        );
        let size_before_shape =
            parse_gradient("radial-gradient(50px 20px ellipse, red, blue)").unwrap();
        assert_eq!(
            size_before_shape.kind,
            GradientKind::Radial(RadialSpec {
                circle: false,
                extent: RadialExtent::ExplicitPx(50.0, 20.0),
                center_x_pct: 50.0,
                center_y_pct: 50.0,
            })
        );
        let rep =
            parse_gradient("repeating-radial-gradient(circle closest-side at center, red, blue)")
                .unwrap();
        assert_eq!(
            rep.kind,
            GradientKind::RepeatingRadial(RadialSpec {
                circle: true,
                extent: RadialExtent::ClosestSide,
                center_x_pct: 50.0,
                center_y_pct: 50.0,
            })
        );
        assert_eq!(rep.angle_deg, 180.0);

        assert_eq!(RadialExtent::default(), RadialExtent::FarthestCorner);
        assert_eq!(RadialSpec::default(), RadialSpec {
            circle: false,
            extent: RadialExtent::FarthestCorner,
            center_x_pct: 50.0,
            center_y_pct: 50.0,
        });
        assert_eq!(GradientKind::default(), GradientKind::Linear);

        for bad in [
            "radial-gradient(circle bogus, red, blue)",
            "radial-gradient(circle 50px 20px, red, blue)",
            "radial-gradient(at, red, blue)",
            "radial-gradient(ellipse at 30% 40% closest-side, red, blue)",
            "radial-gradient(red)",
            "radial-gradient(circle, red)",
        ] {
            assert_eq!(parse_gradient(bad), None, "should reject {bad}");
        }
    }

    #[test]
    fn parses_linear_gradient_kinds_lengths_and_double_positions() {
        let g = parse_gradient("linear-gradient(90deg, red 10px, blue 20px)").unwrap();
        assert_eq!(g.kind, GradientKind::Linear);
        assert_eq!(g.angle_deg, 90.0);
        assert_eq!(g.stops.len(), 2);
        assert_eq!(g.stops[0].px, Some(10.0));
        assert_eq!(g.stops[1].px, Some(20.0));
        assert_eq!(g.stops[0].color, Color::rgb(255, 0, 0));
        assert_eq!(g.stops[1].color, Color::rgb(0, 0, 255));

        let doubled = parse_gradient("linear-gradient(red 10%, green 10% 20%, blue)").unwrap();
        assert_eq!(doubled.stops.len(), 4);
        assert_eq!(doubled.stops[0].color, Color::rgb(255, 0, 0));
        assert!((doubled.stops[0].offset - 0.1).abs() < 1e-5);
        assert_eq!(doubled.stops[1].color, Color::rgb(0, 128, 0));
        assert!((doubled.stops[1].offset - 0.1).abs() < 1e-5);
        assert_eq!(doubled.stops[2].color, Color::rgb(0, 128, 0));
        assert!((doubled.stops[2].offset - 0.2).abs() < 1e-5);
        assert_eq!(doubled.stops[3].color, Color::rgb(0, 0, 255));
        assert!((doubled.stops[3].offset - 1.0).abs() < 1e-5);
        assert!(doubled.stops.iter().all(|s| s.px.is_none()));

        let repeating =
            parse_gradient("repeating-linear-gradient(0deg, red 2px, blue 2px)").unwrap();
        assert_eq!(repeating.kind, GradientKind::RepeatingLinear);
        assert_eq!(repeating.angle_deg, 0.0);
        assert_eq!(repeating.stops[0].px, Some(2.0));
        assert_eq!(repeating.stops[1].px, Some(2.0));

        let em_rem = parse_gradient("linear-gradient(red 1em, blue 2rem)").unwrap();
        assert_eq!(em_rem.stops[0].px, Some(16.0));
        assert_eq!(em_rem.stops[1].px, Some(32.0));
        let pt = parse_gradient("linear-gradient(red 12pt, blue)").unwrap();
        assert_eq!(pt.stops[0].px, Some(16.0));
        assert_eq!(pt.stops[1].px, None);
    }

    #[test]
    fn normalized_for_box_linear_angles_and_repeating_scanlines() {
        let grid = parse_gradient(
            "linear-gradient(rgba(255, 46, 151, .05) 1px, transparent 1px)",
        )
        .unwrap();
        let norm = grid.normalized_for_box(38.0, 38.0);
        assert!((norm.stops[0].offset - 1.0 / 38.0).abs() < 1e-6);
        assert!((norm.stops[1].offset - 1.0 / 38.0).abs() < 1e-6);
        assert!(norm.stops.iter().all(|s| s.px.is_none()));
        assert_eq!(grid.stops[1].px, Some(1.0), "original gradient unchanged");
        assert_eq!(grid.stops[0].px, Some(1.0));

        let scan = parse_gradient(
            "repeating-linear-gradient(0deg, transparent, transparent 2px, rgba(0, 0, 0, .035) 2px, rgba(0, 0, 0, .035) 4px)",
        )
        .unwrap();
        let ns = scan.normalized_for_box(800.0, 4.0);
        let offsets: Vec<f32> = ns.stops.iter().map(|s| s.offset).collect();
        assert_eq!(offsets.len(), 4);
        assert!(offsets[0].abs() < 1e-6);
        assert!((offsets[1] - 0.5).abs() < 1e-6);
        assert!((offsets[2] - 0.5).abs() < 1e-6);
        assert!((offsets[3] - 1.0).abs() < 1e-6);
        assert!(ns.stops.iter().all(|s| s.px.is_none()));
        assert_eq!(scan.stops[1].px, Some(2.0));
        assert_eq!(scan.stops[3].px, Some(4.0));

        let h = parse_gradient("linear-gradient(90deg, red 10px, blue)").unwrap();
        let nh = h.normalized_for_box(200.0, 100.0);
        assert!((nh.stops[0].offset - 0.05).abs() < 1e-6);
        assert!((nh.stops[1].offset - 1.0).abs() < 1e-6);

        let a0 = parse_gradient("linear-gradient(0deg, red 5px, blue 10px)").unwrap();
        let n0 = a0.normalized_for_box(100.0, 50.0);
        assert!((n0.stops[0].offset - 0.1).abs() < 1e-6);
        assert!((n0.stops[1].offset - 0.2).abs() < 1e-6);

        let a45 = parse_gradient("linear-gradient(45deg, red 10px, blue 20px)").unwrap();
        let line45 = 100.0 * 45.0_f32.to_radians().sin() + 100.0 * 45.0_f32.to_radians().cos();
        let n45 = a45.normalized_for_box(100.0, 100.0);
        assert!((n45.stops[0].offset - 10.0 / line45).abs() < 1e-5);
        assert!((n45.stops[1].offset - 20.0 / line45).abs() < 1e-5);

        let zero = a0.normalized_for_box(0.0, 0.0);
        assert!((zero.stops[0].offset - 5.0).abs() < 1e-6);
        assert!((zero.stops[1].offset - 10.0).abs() < 1e-6);

        let no_px = parse_gradient("linear-gradient(red, blue 50%)").unwrap();
        assert_eq!(no_px.normalized_for_box(100.0, 100.0), no_px);
    }

    #[test]
    fn normalized_for_box_radial_extents() {
        let circle = parse_gradient(
            "radial-gradient(circle 100px at center, red 10px, blue 50px)",
        )
        .unwrap();
        let nc = circle.normalized_for_box(200.0, 100.0);
        assert!((nc.stops[0].offset - 0.1).abs() < 1e-6);
        assert!((nc.stops[1].offset - 0.5).abs() < 1e-6);
        assert!(nc.stops.iter().all(|s| s.px.is_none()));
        assert_eq!(circle.stops[0].px, Some(10.0));

        let ellipse = parse_gradient(
            "radial-gradient(ellipse 100px 50px at center, red 10px, blue 50px)",
        )
        .unwrap();
        let ne = ellipse.normalized_for_box(200.0, 100.0);
        assert!((ne.stops[0].offset - 0.1).abs() < 1e-6);
        assert!((ne.stops[1].offset - 0.5).abs() < 1e-6);

        let closest = parse_gradient(
            "radial-gradient(closest-side, red 10px, blue 20px)",
        )
        .unwrap();
        let ncl = closest.normalized_for_box(100.0, 50.0);
        assert!((ncl.stops[0].offset - 0.2).abs() < 1e-6);
        assert!((ncl.stops[1].offset - 0.4).abs() < 1e-6);

        let far_side = parse_gradient(
            "radial-gradient(farthest-side, red 10px, blue 20px)",
        )
        .unwrap();
        let nfs = far_side.normalized_for_box(100.0, 50.0);
        assert!((nfs.stops[0].offset - 0.1).abs() < 1e-6);
        assert!((nfs.stops[1].offset - 0.2).abs() < 1e-6);

        let far_corner = parse_gradient(
            "radial-gradient(farthest-corner, red 10px, blue 20px)",
        )
        .unwrap();
        let diag = 2.0 * (50.0_f32.powi(2) + 25.0_f32.powi(2)).sqrt();
        let nfc = far_corner.normalized_for_box(100.0, 50.0);
        assert!((nfc.stops[0].offset - 10.0 / diag).abs() < 1e-5);
        assert!((nfc.stops[1].offset - 20.0 / diag).abs() < 1e-5);
    }

    #[test]
    fn grid_overlay_two_layer_background() {
        let css = "\
            .grid-overlay { \
              background-image: \
                linear-gradient(rgba(255, 46, 151, .05) 1px, transparent 1px), \
                linear-gradient(90deg, rgba(0, 240, 255, .05) 1px, transparent 1px); \
              background-size: 38px 38px; \
            }";
        let st = styles_for(css, "<div class='grid-overlay'></div>");
        let s = &st[0];
        assert_eq!(s.background_layers.len(), 2);
        for layer in &s.background_layers {
            assert_eq!(layer.size, BackgroundSize::Explicit(38.0, 38.0));
            assert_eq!(layer.repeat, BackgroundRepeat::Repeat);
            assert_eq!(
                layer.position,
                (Length::Px(0.0), Length::Px(0.0))
            );
        }
        let g0 = match &s.background_layers[0].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected gradient, got {other:?}"),
        };
        assert_eq!(g0.kind, GradientKind::Linear);
        assert_eq!(g0.angle_deg, 180.0);
        assert_eq!(g0.stops.len(), 2);
        assert_eq!(g0.stops[0].color, Color::rgba(255, 46, 151, 13));
        assert_eq!(g0.stops[0].px, Some(1.0));
        assert_eq!(g0.stops[1].color, Color::TRANSPARENT);
        assert_eq!(g0.stops[1].px, Some(1.0));
        let n0 = g0.normalized_for_box(38.0, 38.0);
        assert!((n0.stops[0].offset - 1.0 / 38.0).abs() < 1e-6);
        assert!((n0.stops[1].offset - 1.0 / 38.0).abs() < 1e-6);

        let g1 = match &s.background_layers[1].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected gradient, got {other:?}"),
        };
        assert_eq!(g1.kind, GradientKind::Linear);
        assert_eq!(g1.angle_deg, 90.0);
        assert_eq!(g1.stops[0].color, Color::rgba(0, 240, 255, 13));
        assert_eq!(g1.stops[1].px, Some(1.0));
        let n1 = g1.normalized_for_box(38.0, 38.0);
        assert!((n1.stops[1].offset - 1.0 / 38.0).abs() < 1e-6);

        assert_eq!(s.background_image_url, None);
        assert_eq!(s.background_gradient.as_ref(), Some(g0));
        assert_eq!(s.background_size, BackgroundSize::Explicit(38.0, 38.0));
        assert_eq!(s.background_repeat, BackgroundRepeat::Repeat);
        assert_eq!(
            s.background_position,
            (Length::Px(0.0), Length::Px(0.0))
        );
    }

    #[test]
    fn scanlines_repeating_linear_shorthand() {
        let css = "\
            .scanlines { \
              background: repeating-linear-gradient(0deg, transparent, transparent 2px, \
                rgba(0, 0, 0, .035) 2px, rgba(0, 0, 0, .035) 4px); \
            }";
        let st = styles_for(css, "<div class='scanlines'></div>");
        let s = &st[0];
        assert_eq!(s.background_layers.len(), 1);
        let g = match &s.background_layers[0].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected gradient, got {other:?}"),
        };
        assert_eq!(g.kind, GradientKind::RepeatingLinear);
        assert_eq!(g.angle_deg, 0.0);
        assert_eq!(g.stops.len(), 4);
        assert_eq!(g.stops[0].px, None);
        assert_eq!(g.stops[1].px, Some(2.0));
        assert_eq!(g.stops[2].px, Some(2.0));
        assert_eq!(g.stops[3].px, Some(4.0));
        assert_eq!(g.stops[0].color, Color::TRANSPARENT);
        assert_eq!(g.stops[2].color.a, 9);
        let ng = g.normalized_for_box(800.0, 4.0);
        let offsets: Vec<f32> = ng.stops.iter().map(|s| s.offset).collect();
        assert!(offsets[0].abs() < 1e-6);
        assert!((offsets[1] - 0.5).abs() < 1e-6);
        assert!((offsets[2] - 0.5).abs() < 1e-6);
        assert!((offsets[3] - 1.0).abs() < 1e-6);
        assert_eq!(s.background_image_url, None);
        assert_eq!(s.background_gradient.as_ref(), Some(g));
        assert_eq!(s.background_size, BackgroundSize::Auto);
        assert_eq!(s.background_repeat, BackgroundRepeat::Repeat);
        assert_eq!(s.background, Some(Color::TRANSPARENT));
    }

    #[test]
    fn background_image_multilayer_lists_none_and_malformed_layers() {
        let css = "\
            .a { background-image: none; } \
            .b { background-image: url(a.png), linear-gradient(red, blue), url(b.png); } \
            .c { background-image: linear-gradient(red, blue), url(c.png), radial-gradient(circle, red, blue); } \
            .d { background-image: url(a.png), bogus, url(b.png); } \
            .e { background-image: url(keep.png); background-image: bogus; } \
            .f { background-image: none, linear-gradient(red, blue); } \
            .g { background-image: url(\"data:image/svg+xml;utf8,<svg>{}</svg>\"), url(second.png); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div>",
        );
        assert_eq!(st[0].background_layers.len(), 1);
        assert_eq!(st[0].background_layers[0].image, BackgroundImage::None);
        assert_eq!(st[0].background_image_url, None);
        assert!(st[0].background_gradient.is_none());

        assert_eq!(st[1].background_layers.len(), 3);
        assert_eq!(
            st[1].background_layers[0].image,
            BackgroundImage::Url("a.png".to_string())
        );
        assert!(matches!(
            st[1].background_layers[1].image,
            BackgroundImage::Gradient(_)
        ));
        assert_eq!(
            st[1].background_layers[2].image,
            BackgroundImage::Url("b.png".to_string())
        );
        assert_eq!(st[1].background_image_url.as_deref(), Some("a.png"));
        assert!(st[1].background_gradient.is_none());

        assert_eq!(st[2].background_layers.len(), 3);
        assert!(matches!(
            st[2].background_layers[0].image,
            BackgroundImage::Gradient(_)
        ));
        assert_eq!(
            st[2].background_layers[1].image,
            BackgroundImage::Url("c.png".to_string())
        );
        match &st[2].background_layers[2].image {
            BackgroundImage::Gradient(g) => assert!(matches!(g.kind, GradientKind::Radial(_))),
            other => panic!("expected radial gradient, got {other:?}"),
        }
        assert_eq!(st[2].background_image_url.as_deref(), Some("c.png"));
        assert!(st[2].background_gradient.is_none());

        assert_eq!(st[3].background_layers.len(), 2, "malformed layer skipped");
        assert_eq!(st[3].background_image_url.as_deref(), Some("a.png"));

        assert_eq!(st[4].background_layers.len(), 1);
        assert_eq!(st[4].background_image_url.as_deref(), Some("keep.png"));

        assert_eq!(st[5].background_layers.len(), 2);
        assert_eq!(st[5].background_layers[0].image, BackgroundImage::None);
        assert!(matches!(
            st[5].background_layers[1].image,
            BackgroundImage::Gradient(_)
        ));
        assert!(st[5].background_gradient.is_some());

        assert_eq!(st[6].background_layers.len(), 2);
        assert_eq!(
            st[6].background_image_url.as_deref(),
            Some("data:image/svg+xml;utf8,<svg>{}</svg>")
        );
    }

    #[test]
    fn background_size_repeat_position_lists_cycle_layers() {
        let css = "\
            .a { background-image: url(a.png), url(b.png), url(c.png); \
                 background-size: 10px 20px, cover; \
                 background-repeat: no-repeat, repeat-x; \
                 background-position: left top, 50% 50%; } \
            .b { background-image: url(a.png), url(b.png); \
                 background-size: cover; background-repeat: repeat-y; \
                 background-position: right bottom; } \
            .c { background-size: 10px 20px, 30px 40px; \
                 background-repeat: no-repeat, repeat-x; \
                 background-position: left top, right bottom; \
                 background-image: url(a.png), url(b.png); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>",
        );
        assert_eq!(st[0].background_layers.len(), 3);
        assert_eq!(
            st[0].background_layers[0].size,
            BackgroundSize::Explicit(10.0, 20.0)
        );
        assert_eq!(st[0].background_layers[1].size, BackgroundSize::Cover);
        assert_eq!(
            st[0].background_layers[2].size,
            BackgroundSize::Explicit(10.0, 20.0)
        );
        assert_eq!(
            st[0].background_layers[0].repeat,
            BackgroundRepeat::NoRepeat
        );
        assert_eq!(st[0].background_layers[1].repeat, BackgroundRepeat::RepeatX);
        assert_eq!(
            st[0].background_layers[2].repeat,
            BackgroundRepeat::NoRepeat
        );
        assert_eq!(
            st[0].background_layers[0].position,
            (Length::Px(0.0), Length::Px(0.0))
        );
        assert_eq!(
            st[0].background_layers[1].position,
            (Length::Percent(50.0), Length::Percent(50.0))
        );
        assert_eq!(
            st[0].background_layers[2].position,
            (Length::Px(0.0), Length::Px(0.0))
        );

        assert_eq!(st[1].background_layers.len(), 2);
        for layer in &st[1].background_layers {
            assert_eq!(layer.size, BackgroundSize::Cover);
            assert_eq!(layer.repeat, BackgroundRepeat::RepeatY);
            assert_eq!(
                layer.position,
                (Length::Percent(100.0), Length::Percent(100.0))
            );
        }
        assert_eq!(st[1].background_image_url.as_deref(), Some("a.png"));
        assert_eq!(st[1].background_size, BackgroundSize::Cover);
        assert_eq!(st[1].background_repeat, BackgroundRepeat::RepeatY);
        assert_eq!(
            st[1].background_position,
            (Length::Percent(100.0), Length::Percent(100.0))
        );

        assert_eq!(st[2].background_layers.len(), 2);
        assert_eq!(
            st[2].background_layers[0].size,
            BackgroundSize::Explicit(10.0, 20.0)
        );
        assert_eq!(
            st[2].background_layers[1].size,
            BackgroundSize::Explicit(30.0, 40.0)
        );
        assert_eq!(
            st[2].background_layers[0].repeat,
            BackgroundRepeat::NoRepeat
        );
        assert_eq!(st[2].background_layers[1].repeat, BackgroundRepeat::RepeatX);
        assert_eq!(
            st[2].background_layers[1].position,
            (Length::Percent(100.0), Length::Percent(100.0))
        );
        assert_eq!(st[2].background_image_url.as_deref(), Some("a.png"));
        assert_eq!(
            st[2].background_size,
            BackgroundSize::Explicit(10.0, 20.0)
        );
        assert_eq!(st[2].background_repeat, BackgroundRepeat::NoRepeat);
        assert_eq!(
            st[2].background_position,
            (Length::Px(0.0), Length::Px(0.0))
        );
    }

    #[test]
    fn background_shorthand_multilayer_geometry_color_and_reset() {
        let css = "\
            .a { background: linear-gradient(red, blue) center / 50px 50px no-repeat, \
                 url(b.png) right bottom / cover repeat-x #123456; } \
            .b { background: url(a.png) left top / 10px 20px, \
                 linear-gradient(green, yellow) center / contain no-repeat #abcdef; } \
            .c { background: #ff0000; } \
            .d { background: none; } \
            .e { background-image: url(old1.png), url(old2.png); background-size: cover; \
                 background-repeat: no-repeat; background-position: right bottom; \
                 background: #00ff00; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div>",
        );
        assert_eq!(st[0].background_layers.len(), 2);
        assert_eq!(
            st[0].background_layers[0].size,
            BackgroundSize::Explicit(50.0, 50.0)
        );
        assert_eq!(
            st[0].background_layers[0].repeat,
            BackgroundRepeat::NoRepeat
        );
        assert_eq!(
            st[0].background_layers[0].position,
            (Length::Percent(50.0), Length::Percent(50.0))
        );
        assert_eq!(
            st[0].background_layers[1].image,
            BackgroundImage::Url("b.png".to_string())
        );
        assert_eq!(st[0].background_layers[1].size, BackgroundSize::Cover);
        assert_eq!(st[0].background_layers[1].repeat, BackgroundRepeat::RepeatX);
        assert_eq!(
            st[0].background_layers[1].position,
            (Length::Percent(100.0), Length::Percent(100.0))
        );
        assert_eq!(st[0].background, Some(Color::rgb(0x12, 0x34, 0x56)));
        assert_eq!(st[0].background_image_url.as_deref(), Some("b.png"));
        assert!(st[0].background_gradient.is_none());
        assert_eq!(st[0].background_size, BackgroundSize::Cover);
        assert_eq!(st[0].background_repeat, BackgroundRepeat::RepeatX);
        assert_eq!(
            st[0].background_position,
            (Length::Percent(100.0), Length::Percent(100.0))
        );

        assert_eq!(st[1].background_layers.len(), 2);
        assert_eq!(
            st[1].background_layers[0].image,
            BackgroundImage::Url("a.png".to_string())
        );
        assert_eq!(
            st[1].background_layers[0].size,
            BackgroundSize::Explicit(10.0, 20.0)
        );
        assert_eq!(
            st[1].background_layers[0].position,
            (Length::Px(0.0), Length::Px(0.0))
        );
        assert!(matches!(
            st[1].background_layers[1].image,
            BackgroundImage::Gradient(_)
        ));
        assert_eq!(st[1].background_layers[1].size, BackgroundSize::Contain);
        assert_eq!(
            st[1].background_layers[1].repeat,
            BackgroundRepeat::NoRepeat
        );
        assert_eq!(
            st[1].background_layers[1].position,
            (Length::Percent(50.0), Length::Percent(50.0))
        );
        assert_eq!(st[1].background, Some(Color::rgb(0xab, 0xcd, 0xef)));
        assert_eq!(st[1].background_image_url.as_deref(), Some("a.png"));
        assert!(st[1].background_gradient.is_none());
        assert_eq!(
            st[1].background_size,
            BackgroundSize::Explicit(10.0, 20.0)
        );
        assert_eq!(st[1].background_repeat, BackgroundRepeat::Repeat);
        assert_eq!(
            st[1].background_position,
            (Length::Px(0.0), Length::Px(0.0))
        );

        assert_eq!(st[2].background_layers.len(), 1);
        assert_eq!(st[2].background_layers[0].image, BackgroundImage::None);
        assert_eq!(st[2].background, Some(Color::rgb(255, 0, 0)));
        assert_eq!(st[2].background_image_url, None);
        assert!(st[2].background_gradient.is_none());

        assert!(st[3].background_layers.is_empty());
        assert_eq!(st[3].background, None);
        assert_eq!(st[3].background_image_url, None);
        assert!(st[3].background_gradient.is_none());
        assert_eq!(st[3].background_size, BackgroundSize::Auto);
        assert_eq!(st[3].background_repeat, BackgroundRepeat::Repeat);
        assert_eq!(
            st[3].background_position,
            (Length::Px(0.0), Length::Px(0.0))
        );

        assert_eq!(st[4].background_layers.len(), 1);
        assert_eq!(st[4].background_layers[0].image, BackgroundImage::None);
        assert_eq!(st[4].background_size, BackgroundSize::Auto);
        assert_eq!(st[4].background_repeat, BackgroundRepeat::Repeat);
        assert_eq!(st[4].background_image_url, None);
        assert!(st[4].background_gradient.is_none());
        assert_eq!(st[4].background, Some(Color::rgb(0, 255, 0)));
    }

    #[test]
    fn background_longhands_mixed_gradients_var_inline_and_important() {
        let css = "\
            :root { --g1: linear-gradient(red, blue); --bg: url(varbg.png); } \
            .a { background-image: linear-gradient(red 10px, blue 20px), \
                   radial-gradient(circle closest-side at 25% 75%, #fff, #000); \
                 background-size: 20px 30px, 40px 50px; \
                 background-repeat: no-repeat, repeat-x; \
                 background-position: left top, right bottom; } \
            .b { background-image: url(old.png); } \
            .c { background-image: var(--g1), radial-gradient(ellipse closest-side at 30% 40%, red, blue); } \
            .d { background-image: var(--missing, url(fallback.png)); }";
        let st = styles_for(
            css,
            "<div class='a'></div>\
             <div class='b' style='background-image: linear-gradient(90deg, red 10px, blue 20px), url(new.png) !important; background-size: 10px 10px, cover;'></div>\
             <div class='c'></div><div class='d'></div>\
             <div class='e' style='background: var(--bg) center / cover no-repeat;'></div>",
        );
        assert_eq!(st[0].background_layers.len(), 2);
        let g0 = match &st[0].background_layers[0].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected gradient, got {other:?}"),
        };
        assert_eq!(g0.kind, GradientKind::Linear);
        assert_eq!(g0.stops[0].px, Some(10.0));
        assert_eq!(g0.stops[1].px, Some(20.0));
        let g1 = match &st[0].background_layers[1].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected radial gradient, got {other:?}"),
        };
        assert_eq!(
            g1.kind,
            GradientKind::Radial(RadialSpec {
                circle: true,
                extent: RadialExtent::ClosestSide,
                center_x_pct: 25.0,
                center_y_pct: 75.0,
            })
        );
        assert_eq!(
            st[0].background_layers[0].size,
            BackgroundSize::Explicit(20.0, 30.0)
        );
        assert_eq!(
            st[0].background_layers[1].size,
            BackgroundSize::Explicit(40.0, 50.0)
        );
        assert_eq!(
            st[0].background_layers[0].repeat,
            BackgroundRepeat::NoRepeat
        );
        assert_eq!(st[0].background_layers[1].repeat, BackgroundRepeat::RepeatX);
        assert_eq!(
            st[0].background_layers[1].position,
            (Length::Percent(100.0), Length::Percent(100.0))
        );
        assert_eq!(
            st[0].background_size,
            BackgroundSize::Explicit(20.0, 30.0)
        );
        assert_eq!(st[0].background_gradient.as_ref(), Some(g0));

        assert_eq!(st[1].background_layers.len(), 2);
        assert!(matches!(
            st[1].background_layers[0].image,
            BackgroundImage::Gradient(_)
        ));
        assert_eq!(
            st[1].background_layers[1].image,
            BackgroundImage::Url("new.png".to_string())
        );
        assert_eq!(st[1].background_image_url.as_deref(), Some("new.png"));
        assert!(st[1].background_gradient.is_none());
        assert_eq!(st[1].background_size, BackgroundSize::Cover);
        assert_eq!(
            st[1].background_layers[0].size,
            BackgroundSize::Explicit(10.0, 10.0)
        );
        assert_eq!(st[1].background_layers[1].size, BackgroundSize::Cover);

        assert_eq!(st[2].background_layers.len(), 2);
        assert!(matches!(
            &st[2].background_layers[0].image,
            BackgroundImage::Gradient(g) if g.kind == GradientKind::Linear
        ));
        match &st[2].background_layers[1].image {
            BackgroundImage::Gradient(g) => assert_eq!(
                g.kind,
                GradientKind::Radial(RadialSpec {
                    circle: false,
                    extent: RadialExtent::ClosestSide,
                    center_x_pct: 30.0,
                    center_y_pct: 40.0,
                })
            ),
            other => panic!("expected radial gradient, got {other:?}"),
        }

        assert_eq!(st[3].background_layers.len(), 1);
        assert_eq!(
            st[3].background_image_url.as_deref(),
            Some("fallback.png")
        );

        assert_eq!(st[4].background_layers.len(), 1);
        assert_eq!(
            st[4].background_layers[0].image,
            BackgroundImage::Url("varbg.png".to_string())
        );
        assert_eq!(st[4].background_layers[0].size, BackgroundSize::Cover);
        assert_eq!(
            st[4].background_layers[0].repeat,
            BackgroundRepeat::NoRepeat
        );
        assert_eq!(
            st[4].background_layers[0].position,
            (Length::Percent(50.0), Length::Percent(50.0))
        );
    }

    #[test]
    fn background_stop_lengths_resolve_against_style_and_position_context() {
        let css = "\
            .a { font-size: 20px; background-image: linear-gradient(red 1em, blue 2rem, green 12pt); } \
            .b { background-image: linear-gradient(red 10px 20px, blue 30px); } \
            .c { background-image: radial-gradient(circle at 10px 20px, red, blue); } \
            .d { background-image: radial-gradient(ellipse at left top, red, blue); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div><div class='d'></div>",
        );
        let ga = match &st[0].background_layers[0].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected gradient, got {other:?}"),
        };
        assert_eq!(ga.stops.len(), 3);
        assert_eq!(ga.stops[0].px, Some(20.0));
        assert_eq!(ga.stops[1].px, Some(32.0));
        assert_eq!(ga.stops[2].px, Some(16.0));

        let gb = match &st[1].background_layers[0].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected gradient, got {other:?}"),
        };
        assert_eq!(gb.stops.len(), 3);
        assert_eq!(gb.stops[0].px, Some(10.0));
        assert_eq!(gb.stops[1].px, Some(20.0));
        assert_eq!(gb.stops[2].px, Some(30.0));
        let nb = gb.normalized_for_box(100.0, 100.0);
        assert!((nb.stops[0].offset - 0.1).abs() < 1e-4);
        assert!((nb.stops[1].offset - 0.2).abs() < 1e-4);
        assert!((nb.stops[2].offset - 0.3).abs() < 1e-4);

        let gc = match &st[2].background_layers[0].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected radial gradient, got {other:?}"),
        };
        match &gc.kind {
            GradientKind::Radial(spec) => {
                assert!(spec.circle);
                assert!((spec.center_x_pct - 10.0).abs() < 1e-5);
                assert!((spec.center_y_pct - 20.0).abs() < 1e-5);
            }
            other => panic!("expected radial, got {other:?}"),
        }
        let gd = match &st[3].background_layers[0].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected radial gradient, got {other:?}"),
        };
        match &gd.kind {
            GradientKind::Radial(spec) => {
                assert!(!spec.circle);
                assert!(spec.center_x_pct.abs() < 1e-5);
                assert!(spec.center_y_pct.abs() < 1e-5);
                assert_eq!(spec.extent, RadialExtent::FarthestCorner);
            }
            other => panic!("expected radial, got {other:?}"),
        }
    }

    #[test]
    fn background_gradient_function_commas_color_mix_hsl_and_rgb() {
        let css = "\
            .a { background-image: linear-gradient(90deg, hsl(120, 100%, 50%) 10px, \
                   color-mix(in srgb, #ff0000 20%, transparent) 20px), \
                 radial-gradient(circle at 50% 50%, var(--c, #00f) 5px, transparent 5px); } \
            .b { background-image: linear-gradient(rgb(255, 0, 0) 1px, rgb(0, 0, 255) 1px); }";
        let st = styles_for(css, "<div class='a'></div><div class='b'></div>");
        assert_eq!(st[0].background_layers.len(), 2);
        let g0 = match &st[0].background_layers[0].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected gradient, got {other:?}"),
        };
        assert_eq!(g0.stops.len(), 2);
        assert_eq!(g0.stops[0].color, Color::rgb(0, 255, 0));
        assert_eq!(g0.stops[1].color, Color::rgba(255, 0, 0, 51));
        assert_eq!(g0.stops[0].px, Some(10.0));
        assert_eq!(g0.stops[1].px, Some(20.0));
        let g1 = match &st[0].background_layers[1].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected radial gradient, got {other:?}"),
        };
        assert_eq!(g1.stops.len(), 2);
        assert_eq!(g1.stops[0].color, Color::rgb(0, 0, 255));
        assert_eq!(g1.stops[1].color, Color::TRANSPARENT);
        assert_eq!(g1.stops[0].px, Some(5.0));
        assert_eq!(g1.stops[1].px, Some(5.0));

        let gb = match &st[1].background_layers[0].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected gradient, got {other:?}"),
        };
        assert_eq!(gb.stops.len(), 2);
        assert_eq!(gb.stops[0].color, Color::rgb(255, 0, 0));
        assert_eq!(gb.stops[1].color, Color::rgb(0, 0, 255));
        assert_eq!(gb.stops[0].px, Some(1.0));
    }

    #[test]
    fn background_layers_wide_keywords_inherit_and_initial() {
        let css = "\
            body { background-image: url(p1.png), linear-gradient(red, blue); \
                   background-size: 10px 20px, cover; \
                   background-repeat: no-repeat, repeat-x; \
                   background-position: left top, right bottom; } \
            .plain { color: red; } \
            .full { background: inherit; } \
            .imgonly { background-image: inherit; } \
            .ini { background-image: url(old.png), url(old2.png); \
                   background-image: initial; background-size: cover; \
                   background-size: initial; } \
            .sizeonly { background-image: url(a.png), url(b.png); background-size: inherit; }";
        let st = styles_for(
            css,
            "<div class='plain'></div><div class='full'></div><div class='imgonly'></div>\
             <div class='ini'></div><div class='sizeonly'></div>",
        );
        assert!(st[0].background_layers.is_empty());
        assert_eq!(st[0].background_image_url, None);
        assert!(st[0].background_gradient.is_none());
        assert_eq!(st[0].background_size, BackgroundSize::Auto);

        assert_eq!(st[1].background_layers.len(), 2);
        assert_eq!(
            st[1].background_layers[0].image,
            BackgroundImage::Url("p1.png".to_string())
        );
        assert!(matches!(
            st[1].background_layers[1].image,
            BackgroundImage::Gradient(_)
        ));
        assert_eq!(
            st[1].background_layers[0].size,
            BackgroundSize::Explicit(10.0, 20.0)
        );
        assert_eq!(st[1].background_layers[1].size, BackgroundSize::Cover);
        assert_eq!(
            st[1].background_layers[0].repeat,
            BackgroundRepeat::NoRepeat
        );
        assert_eq!(st[1].background_layers[1].repeat, BackgroundRepeat::RepeatX);
        assert_eq!(
            st[1].background_layers[1].position,
            (Length::Percent(100.0), Length::Percent(100.0))
        );
        assert_eq!(st[1].background_image_url.as_deref(), Some("p1.png"));
        assert_eq!(st[1].background_size, BackgroundSize::Explicit(10.0, 20.0));
        assert_eq!(st[1].background_repeat, BackgroundRepeat::NoRepeat);

        assert_eq!(st[2].background_layers.len(), 2);
        assert_eq!(
            st[2].background_layers[0].image,
            BackgroundImage::Url("p1.png".to_string())
        );
        assert_eq!(st[2].background_layers[0].size, BackgroundSize::Auto);
        assert_eq!(st[2].background_layers[1].size, BackgroundSize::Auto);
        assert_eq!(st[2].background_image_url.as_deref(), Some("p1.png"));
        assert_eq!(st[2].background_size, BackgroundSize::Auto);

        assert!(st[3].background_layers.is_empty());
        assert_eq!(st[3].background_image_url, None);
        assert!(st[3].background_gradient.is_none());
        assert_eq!(st[3].background_size, BackgroundSize::Auto);

        assert_eq!(st[4].background_layers.len(), 2);
        assert_eq!(
            st[4].background_layers[0].size,
            BackgroundSize::Explicit(10.0, 20.0)
        );
        assert_eq!(st[4].background_layers[1].size, BackgroundSize::Cover);
        assert_eq!(st[4].background_size, BackgroundSize::Explicit(10.0, 20.0));
        assert_eq!(st[4].background_image_url.as_deref(), Some("a.png"));
    }

    #[test]
    fn gradient_px_normalization_copies_preserve_repeating_overflow() {
        let g = parse_gradient("linear-gradient(90deg, red 10px, blue 20px)").unwrap();
        assert_eq!(g.stops[0].px, Some(10.0));
        let n1 = g.normalized_for_box(100.0, 100.0);
        assert!((n1.stops[0].offset - 0.1).abs() < 1e-6);
        assert!((n1.stops[1].offset - 0.2).abs() < 1e-6);
        assert!(n1.stops.iter().all(|s| s.px.is_none()));
        assert_eq!(g.stops[0].px, Some(10.0), "original preserved");
        let n2 = g.normalized_for_box(200.0, 100.0);
        assert!((n2.stops[0].offset - 0.05).abs() < 1e-6);
        assert!((n2.stops[1].offset - 0.1).abs() < 1e-6);

        let long = parse_gradient(
            "repeating-linear-gradient(90deg, red 10px, blue 300px)",
        )
        .unwrap();
        let nl = long.normalized_for_box(100.0, 100.0);
        assert!((nl.stops[0].offset - 0.1).abs() < 1e-6);
        assert!((nl.stops[1].offset - 3.0).abs() < 1e-6, "not clamped above 1");

        let plain = parse_gradient("linear-gradient(red, blue)").unwrap();
        assert_eq!(plain.normalized_for_box(100.0, 100.0), plain);
    }

    #[test]
    fn background_shorthand_color_only_transparent_and_reset_layers() {
        let css = "\
            .a { background-color: #112233; background: #abcdef; } \
            .b { background: transparent; } \
            .c { background: rgba(255, 0, 0, .5); } \
            .d { background-image: url(a.png), url(b.png); background-size: cover; background: #000; } \
            .e { background: linear-gradient(to bottom right, transparent, #000); } \
            .f { background: url(x.png); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>",
        );
        assert_eq!(st[0].background_layers.len(), 1);
        assert_eq!(st[0].background_layers[0].image, BackgroundImage::None);
        assert_eq!(st[0].background_layers[0].size, BackgroundSize::Auto);
        assert_eq!(st[0].background_layers[0].repeat, BackgroundRepeat::Repeat);
        assert_eq!(st[0].background, Some(Color::rgb(0xab, 0xcd, 0xef)));
        assert_eq!(st[0].background_image_url, None);
        assert!(st[0].background_gradient.is_none());

        assert!(st[1].background_layers.is_empty());
        assert_eq!(st[1].background, None);
        assert_eq!(st[1].background_image_url, None);

        assert_eq!(st[2].background_layers.len(), 1);
        assert_eq!(st[2].background_layers[0].image, BackgroundImage::None);
        assert_eq!(st[2].background, Some(Color::rgba(255, 0, 0, 128)));

        assert_eq!(st[3].background_layers.len(), 1);
        assert_eq!(st[3].background_layers[0].image, BackgroundImage::None);
        assert_eq!(st[3].background_layers[0].size, BackgroundSize::Auto);
        assert_eq!(st[3].background, Some(Color::BLACK));
        assert_eq!(st[3].background_image_url, None);
        assert!(st[3].background_gradient.is_none());

        assert_eq!(st[4].background_layers.len(), 1);
        let ge = match &st[4].background_layers[0].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected gradient, got {other:?}"),
        };
        assert_eq!(ge.angle_deg, 135.0);
        assert_eq!(ge.kind, GradientKind::Linear);
        assert_eq!(st[4].background, Some(Color::TRANSPARENT));
        assert_eq!(st[4].background_gradient.as_ref(), Some(ge));

        assert_eq!(st[5].background_layers.len(), 1);
        assert_eq!(
            st[5].background_layers[0].image,
            BackgroundImage::Url("x.png".to_string())
        );
        assert_eq!(st[5].background, None);
        assert_eq!(st[5].background_image_url.as_deref(), Some("x.png"));
        assert!(st[5].background_gradient.is_none());
    }

    #[test]
    fn background_longhand_invalid_values_keep_previous_state() {
        let css = "\
            .a { background-image: url(ok.png); background-image: bogus; } \
            .b { background-image: url(a.png), url(b.png); background-size: cover; \
                 background-size: bogus; } \
            .c { background-image: url(a.png), url(b.png); background-repeat: no-repeat; \
                 background-repeat: bogus; } \
            .d { background-image: url(a.png), url(b.png); background-position: left top; \
                 background-position: bogus; } \
            .e { background-image: url(a.png); \
                 background-image: url(b.png), linear-gradient(red, blue); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div>",
        );
        assert_eq!(st[0].background_layers.len(), 1);
        assert_eq!(
            st[0].background_layers[0].image,
            BackgroundImage::Url("ok.png".to_string())
        );
        assert_eq!(st[0].background_image_url.as_deref(), Some("ok.png"));

        assert_eq!(st[1].background_layers.len(), 2);
        for layer in &st[1].background_layers {
            assert_eq!(layer.size, BackgroundSize::Cover);
            assert_eq!(layer.repeat, BackgroundRepeat::Repeat);
        }
        assert_eq!(st[1].background_size, BackgroundSize::Cover);

        assert_eq!(st[2].background_layers.len(), 2);
        for layer in &st[2].background_layers {
            assert_eq!(layer.repeat, BackgroundRepeat::NoRepeat);
        }
        assert_eq!(st[2].background_repeat, BackgroundRepeat::NoRepeat);

        assert_eq!(st[3].background_layers.len(), 2);
        for layer in &st[3].background_layers {
            assert_eq!(layer.position, (Length::Px(0.0), Length::Px(0.0)));
            assert_eq!(layer.repeat, BackgroundRepeat::Repeat);
        }

        assert_eq!(st[4].background_layers.len(), 2);
        assert_eq!(
            st[4].background_layers[0].image,
            BackgroundImage::Url("b.png".to_string())
        );
        assert!(matches!(
            st[4].background_layers[1].image,
            BackgroundImage::Gradient(_)
        ));
        assert_eq!(st[4].background_image_url.as_deref(), Some("b.png"));
    }

    #[test]
    fn background_var_multilayer_shorthand_and_calc_lengths() {
        let css = "\
            :root { --layer: linear-gradient(red 1em, blue 2rem); \
                    --sizes: 10px 20px, cover; --repeat: no-repeat, repeat-x; } \
            .a { font-size: 10px; background-image: var(--layer), url(second.png); \
                 background-size: var(--sizes); background-repeat: var(--repeat); } \
            .b { background: var(--layer) center / 10px 20px no-repeat, \
                 radial-gradient(circle closest-side at 10% 20%, #fff, #000) left top / cover repeat-x; }";
        let st = styles_for(css, "<div class='a'></div><div class='b'></div>");
        assert_eq!(st[0].background_layers.len(), 2);
        let ga = match &st[0].background_layers[0].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected gradient, got {other:?}"),
        };
        assert_eq!(ga.stops[0].px, Some(10.0));
        assert_eq!(ga.stops[1].px, Some(32.0));
        assert_eq!(
            st[0].background_layers[0].size,
            BackgroundSize::Explicit(10.0, 20.0)
        );
        assert_eq!(st[0].background_layers[1].size, BackgroundSize::Cover);
        assert_eq!(
            st[0].background_layers[0].repeat,
            BackgroundRepeat::NoRepeat
        );
        assert_eq!(st[0].background_layers[1].repeat, BackgroundRepeat::RepeatX);
        assert_eq!(st[0].background_image_url.as_deref(), Some("second.png"));
        assert!(st[0].background_gradient.is_none());
        assert_eq!(st[0].background_size, BackgroundSize::Cover);
        assert_eq!(st[0].background_repeat, BackgroundRepeat::RepeatX);

        assert_eq!(st[1].background_layers.len(), 2);
        let gb = match &st[1].background_layers[0].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected gradient, got {other:?}"),
        };
        assert_eq!(gb.stops[0].px, Some(16.0));
        assert_eq!(gb.stops[1].px, Some(32.0));
        assert_eq!(
            st[1].background_layers[0].size,
            BackgroundSize::Explicit(10.0, 20.0)
        );
        assert_eq!(
            st[1].background_layers[0].repeat,
            BackgroundRepeat::NoRepeat
        );
        assert_eq!(
            st[1].background_layers[0].position,
            (Length::Percent(50.0), Length::Percent(50.0))
        );
        match &st[1].background_layers[1].image {
            BackgroundImage::Gradient(g) => assert_eq!(
                g.kind,
                GradientKind::Radial(RadialSpec {
                    circle: true,
                    extent: RadialExtent::ClosestSide,
                    center_x_pct: 10.0,
                    center_y_pct: 20.0,
                })
            ),
            other => panic!("expected radial gradient, got {other:?}"),
        }
        assert_eq!(st[1].background_layers[1].size, BackgroundSize::Cover);
        assert_eq!(st[1].background_layers[1].repeat, BackgroundRepeat::RepeatX);
        assert_eq!(
            st[1].background_layers[1].position,
            (Length::Px(0.0), Length::Px(0.0))
        );
        assert_eq!(st[1].background_image_url, None);
        assert_eq!(st[1].background_gradient.as_ref(), Some(gb));
        assert_eq!(
            st[1].background_size,
            BackgroundSize::Explicit(10.0, 20.0)
        );
        assert_eq!(st[1].background_repeat, BackgroundRepeat::NoRepeat);
        assert_eq!(
            st[1].background_position,
            (Length::Percent(50.0), Length::Percent(50.0))
        );
    }

    #[test]
    fn parse_css_color_valid_invalid_and_non_ascii() {
        assert_eq!(parse_css_color("#fff"), Some(Color::rgb(255, 255, 255)));
        assert_eq!(parse_css_color("  #1a56db  "), Some(Color::rgb(0x1a, 0x56, 0xdb)));
        assert_eq!(
            parse_css_color("#11223380"),
            Some(Color::rgba(0x11, 0x22, 0x33, 0x80))
        );
        assert_eq!(parse_css_color("rgb(10, 20, 30)"), Some(Color::rgb(10, 20, 30)));
        assert_eq!(parse_css_color("rgba(0,0,0,0.5)"), Some(Color::rgba(0, 0, 0, 128)));
        assert_eq!(
            parse_css_color("hsla(0, 0%, 50%, 0.5)"),
            Some(Color::rgba(128, 128, 128, 128))
        );
        assert_eq!(parse_css_color("hsl(120, 100%, 50%)"), Some(Color::rgb(0, 255, 0)));
        assert_eq!(parse_css_color("rebeccapurple"), Some(Color::rgb(102, 51, 153)));
        assert_eq!(parse_css_color("CornflowerBlue"), Some(Color::rgb(100, 149, 237)));
        assert_eq!(parse_css_color(" transparent "), Some(Color::TRANSPARENT));
        // currentColor is context-dependent; standalone parser maps it to the
        // initial color value (black) rather than failing.
        assert_eq!(parse_css_color("currentColor"), Some(Color::BLACK));

        for bad in [
            "", "   ", "nope", "notacolor", "#12", "#12345", "rgb(1, 2)",
            "rgb(1, 2, 3", "var(--c)", "url(x.png)", "éééééé", "色", "rgb(色, 0, 0)",
            "hsl(120, 100%, 50%) 50%",
        ] {
            assert_eq!(parse_css_color(bad), None, "should reject {bad:?}");
        }
    }

    #[test]
    fn stroke_and_fill_color_values() {
        let css = "\
            .a { stroke: #ff0000; fill: rebeccapurple; } \
            .b { stroke: rgba(0, 0, 0, 0.5); fill: transparent; } \
            .c { stroke: none; fill: none; } \
            .d { stroke: nope; fill: bogus; } \
            .e { fill: hsl(120, 100%, 50%); stroke: #123456; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div>",
        );
        assert_eq!(st[0].stroke, Some(Color::rgb(255, 0, 0)));
        assert_eq!(st[0].fill, Some(Color::rgb(102, 51, 153)));
        assert_eq!(st[1].stroke, Some(Color::rgba(0, 0, 0, 128)));
        assert_eq!(st[1].fill, Some(Color::TRANSPARENT));
        assert_eq!(st[2].stroke, Some(Color::TRANSPARENT));
        assert_eq!(st[2].fill, Some(Color::TRANSPARENT));
        // Invalid declarations are ignored: fields stay unset.
        assert_eq!(st[3].stroke, None);
        assert_eq!(st[3].fill, None);
        assert_eq!(st[4].stroke, Some(Color::rgb(0x12, 0x34, 0x56)));
        assert_eq!(st[4].fill, Some(Color::rgb(0, 255, 0)));
    }

    #[test]
    fn stroke_fill_currentcolor_var_and_inline_important() {
        let css = "\
            :root { --paint: #123456; --w: 3px; } \
            .a { color: rgba(10, 20, 30, 0.5); stroke: currentColor; fill: currentcolor; } \
            .b { stroke: var(--paint); fill: var(--missing, rgb(1, 2, 3)); stroke-width: var(--w); } \
            .c { stroke: red !important; fill: blue; } \
            .d { fill: red; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div>\
             <div class='c' style='stroke: green'></div>\
             <div class='d' style='fill: var(--paint) !important'></div>",
        );
        let c = Color::rgba(10, 20, 30, 128);
        assert_eq!(st[0].stroke, Some(c));
        assert_eq!(st[0].fill, Some(c));
        assert_eq!(st[1].stroke, Some(Color::rgb(0x12, 0x34, 0x56)));
        assert_eq!(st[1].fill, Some(Color::rgb(1, 2, 3)));
        assert_eq!(st[1].stroke_width, Some(3.0));
        // Author !important beats inline normal; inline !important wins and
        // var() works in inline style.
        assert_eq!(st[2].stroke, Some(Color::rgb(255, 0, 0)));
        assert_eq!(st[2].fill, Some(Color::rgb(0, 0, 255)));
        assert_eq!(st[3].fill, Some(Color::rgb(0x12, 0x34, 0x56)));
    }

    #[test]
    fn stroke_width_units_keywords_and_calc() {
        let css = "\
            .a { font-size: 10px; stroke-width: 2; } \
            .b { font-size: 10px; stroke-width: 3px; } \
            .c { font-size: 10px; stroke-width: 1.5em; } \
            .d { font-size: 10px; stroke-width: 2rem; } \
            .e { font-size: 10px; stroke-width: 6pt; } \
            .f { font-size: 10px; stroke-width: calc(10px + 2em); } \
            .g { font-size: 10px; stroke-width: thin; } \
            .h { font-size: 10px; stroke-width: medium; } \
            .i { font-size: 10px; stroke-width: thick; } \
            .j { font-size: 10px; stroke-width: 0; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div><div class='i'></div>\
             <div class='j'></div>",
        );
        assert_eq!(st[0].stroke_width, Some(2.0));
        assert_eq!(st[1].stroke_width, Some(3.0));
        assert_eq!(st[2].stroke_width, Some(15.0));
        assert_eq!(st[3].stroke_width, Some(32.0));
        assert!((st[4].stroke_width.unwrap() - 8.0).abs() < 0.01);
        assert_eq!(st[5].stroke_width, Some(30.0));
        assert_eq!(st[6].stroke_width, Some(1.0));
        assert_eq!(st[7].stroke_width, Some(3.0));
        assert_eq!(st[8].stroke_width, Some(5.0));
        assert_eq!(st[9].stroke_width, Some(0.0));
    }

    #[test]
    fn stroke_width_invalid_and_percentage_values_ignored() {
        let css = "\
            .a { font-size: 10px; stroke-width: 4px; stroke-width: 10%; } \
            .b { font-size: 10px; stroke-width: -2px; } \
            .c { font-size: 10px; stroke-width: -1; } \
            .d { font-size: 10px; stroke-width: bogus; } \
            .e { font-size: 10px; stroke-width: calc(10% + 1px); } \
            .f { font-size: 10px; stroke-width: 2px 3px; } \
            .g { font-size: 10px; stroke-width: 4px; stroke-width: calc(1px - 3px); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div>",
        );
        assert_eq!(st[0].stroke_width, Some(4.0));
        assert_eq!(st[1].stroke_width, None);
        assert_eq!(st[2].stroke_width, None);
        assert_eq!(st[3].stroke_width, None);
        assert_eq!(st[4].stroke_width, None);
        assert_eq!(st[5].stroke_width, None);
        assert_eq!(st[6].stroke_width, Some(4.0));
    }

    #[test]
    fn stroke_fill_and_width_inherit_from_parent_and_override() {
        let css = "\
            .parent { stroke: red; fill: blue; stroke-width: 2; } \
            .child {} \
            .override { font-size: 10px; stroke: green; fill: none; stroke-width: 1em; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='parent'><div class='child'></div>\
             <div class='override'></div></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let parent_el = body.elements().next().unwrap();
        let parent = compute_style(parent_el, &bs, sheets, 16.0, vp(), &[html_el, body]);
        let children: Vec<_> = parent_el.elements().collect();
        let anc = [html_el, body, parent_el];
        let child = compute_style(children[0], &parent, sheets, 16.0, vp(), &anc);
        let over = compute_style(children[1], &parent, sheets, 16.0, vp(), &anc);

        assert_eq!(parent.stroke, Some(Color::rgb(255, 0, 0)));
        assert_eq!(parent.fill, Some(Color::rgb(0, 0, 255)));
        assert_eq!(parent.stroke_width, Some(2.0));
        // Inherited through empty `.child {}`.
        assert_eq!(child.stroke, Some(Color::rgb(255, 0, 0)));
        assert_eq!(child.fill, Some(Color::rgb(0, 0, 255)));
        assert_eq!(child.stroke_width, Some(2.0));
        // Explicit declarations override inherited values.
        assert_eq!(over.stroke, Some(Color::rgb(0, 128, 0)));
        assert_eq!(over.fill, Some(Color::TRANSPARENT));
        assert_eq!(over.stroke_width, Some(10.0));
    }

    #[test]
    fn stroke_fill_wide_keywords_inherit_initial_unset() {
        let css = "\
            .parent { stroke: red; fill: blue; stroke-width: 2px; } \
            .inh { stroke: inherit; fill: inherit; stroke-width: inherit; } \
            .ini { stroke: initial; fill: initial; stroke-width: initial; } \
            .uns { stroke: unset; fill: unset; stroke-width: unset; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='parent'><div class='inh'></div>\
             <div class='ini'></div><div class='uns'></div></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let parent_el = body.elements().next().unwrap();
        let parent = compute_style(parent_el, &bs, sheets, 16.0, vp(), &[html_el, body]);
        let children: Vec<_> = parent_el.elements().collect();
        let anc = [html_el, body, parent_el];
        let inh = compute_style(children[0], &parent, sheets, 16.0, vp(), &anc);
        let ini = compute_style(children[1], &parent, sheets, 16.0, vp(), &anc);
        let uns = compute_style(children[2], &parent, sheets, 16.0, vp(), &anc);

        assert_eq!(inh.stroke, Some(Color::rgb(255, 0, 0)));
        assert_eq!(inh.fill, Some(Color::rgb(0, 0, 255)));
        assert_eq!(inh.stroke_width, Some(2.0));
        assert_eq!(uns.stroke, Some(Color::rgb(255, 0, 0)));
        assert_eq!(uns.fill, Some(Color::rgb(0, 0, 255)));
        assert_eq!(uns.stroke_width, Some(2.0));
        assert_eq!(ini.stroke, None);
        assert_eq!(ini.fill, None);
        assert_eq!(ini.stroke_width, None);
    }

    #[test]
    fn supports_conditions_recognize_svg_paint_properties() {
        let css = "\
            @supports (stroke: red) { .a { stroke: red; } } \
            @supports (fill: none) { .b { fill: none; } } \
            @supports (stroke-width: thin) { .c { stroke-width: 1; } } \
            @supports (stroke-width: 2) { .d { stroke-width: 2; } } \
            @supports (stroke-width: calc(1px + 2px)) { .e { stroke-width: 3px; } } \
            @supports (stroke: bogus) { .bad1 { stroke: red; } } \
            @supports (fill: 10px) { .bad2 { fill: red; } } \
            @supports (stroke-width: 10%) { .bad3 { stroke-width: 2; } } \
            @supports (stroke-width: -1px) { .bad4 { stroke-width: 2; } } \
            @supports (stroke-width: bogus) { .bad5 { stroke-width: 2; } } \
            @supports (stroke: var(--paint)) { .f { stroke: red; } }";
        let sheet = parse_stylesheet(css);
        let classes: Vec<String> = sheet
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes.join("."))
            .collect();
        assert_eq!(classes, vec!["a", "b", "c", "d", "e", "f"]);
    }

    #[test]
    fn stroke_dasharray_parsing_lengths_none_odd_and_invalid() {
        let css = "\
            .none { stroke-dasharray: 12 900; stroke-dasharray: none; } \
            .one { stroke-dasharray: 5; } \
            .two { stroke-dasharray: 12 900; } \
            .comma { font-size: 10px; stroke-dasharray: 1em, 2px, 3; } \
            .multi { stroke-dasharray: 1px 2px 3px 4px; } \
            .odd { stroke-dasharray: 1px 2px 3px; } \
            .neg { stroke-dasharray: 4 5; stroke-dasharray: -1 2; } \
            .zero { stroke-dasharray: 4 5; stroke-dasharray: 0 0; } \
            .bogus { stroke-dasharray: nope; } \
            .pct { stroke-dasharray: 50% 10px; } \
            .mixed { stroke-dasharray: 10px bad; } \
            .empty { stroke-dasharray: 10px,,20px; } \
            .calc { font-size: 10px; stroke-dasharray: calc(2px + 1em) 4px; } \
            .unset { stroke-dasharray: 2 3; stroke-dasharray: initial; }";
        let st = styles_for(
            css,
            "<div class='none'></div><div class='one'></div><div class='two'></div>\
             <div class='comma'></div><div class='multi'></div><div class='odd'></div>\
             <div class='neg'></div><div class='zero'></div><div class='bogus'></div>\
             <div class='pct'></div><div class='mixed'></div><div class='empty'></div>\
             <div class='calc'></div><div class='unset'></div>",
        );
        assert_eq!(st[0].stroke_dasharray, None);
        assert_eq!(st[1].stroke_dasharray, Some(vec![5.0]));
        assert_eq!(st[2].stroke_dasharray, Some(vec![12.0, 900.0]));
        assert_eq!(st[3].stroke_dasharray, Some(vec![10.0, 2.0, 3.0]));
        assert_eq!(st[4].stroke_dasharray, Some(vec![1.0, 2.0, 3.0, 4.0]));
        // Odd lists stay as authored.
        assert_eq!(st[5].stroke_dasharray, Some(vec![1.0, 2.0, 3.0]));
        // Invalid declarations are ignored, preserving prior values.
        assert_eq!(st[6].stroke_dasharray, Some(vec![4.0, 5.0]));
        assert_eq!(st[7].stroke_dasharray, Some(vec![4.0, 5.0]));
        assert_eq!(st[8].stroke_dasharray, None);
        assert_eq!(st[9].stroke_dasharray, None);
        assert_eq!(st[10].stroke_dasharray, None);
        assert_eq!(st[11].stroke_dasharray, None);
        assert_eq!(st[12].stroke_dasharray, Some(vec![12.0, 4.0]));
        assert_eq!(st[13].stroke_dasharray, None);
    }

    #[test]
    fn stroke_dashoffset_parse_units_negative_and_invalid() {
        let css = "\
            .a { stroke-dashoffset: 10; } \
            .b { stroke-dashoffset: -920; } \
            .c { stroke-dashoffset: -920px; } \
            .d { font-size: 10px; stroke-dashoffset: 1em; } \
            .e { stroke-dashoffset: calc(10px - 30px); } \
            .f { stroke-dashoffset: 4px; stroke-dashoffset: none; } \
            .g { stroke-dashoffset: auto; } \
            .h { stroke-dashoffset: 10%; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div>",
        );
        assert_eq!(st[0].stroke_dashoffset, 10.0);
        assert_eq!(st[1].stroke_dashoffset, -920.0);
        assert_eq!(st[2].stroke_dashoffset, -920.0);
        assert_eq!(st[3].stroke_dashoffset, 10.0);
        assert_eq!(st[4].stroke_dashoffset, -20.0);
        assert_eq!(st[5].stroke_dashoffset, 4.0);
        assert_eq!(st[6].stroke_dashoffset, 0.0);
        assert_eq!(st[7].stroke_dashoffset, 0.0);
        assert_eq!(ComputedStyle::initial().stroke_dashoffset, 0.0);
    }

    #[test]
    fn r_property_parse_bounds_and_non_inheritance() {
        let css = "\
            .a { r: 3; } \
            .b { r: 4.5; } \
            .c { font-size: 10px; r: 1em; } \
            .d { r: 10px; } \
            .e { r: -1; } \
            .f { r: 12px; r: -2px; } \
            .g { r: auto; } \
            .h { r: 10%; } \
            .i { r: 0; } \
            .parent { r: 5; } \
            .child {} \
            .rinh { r: inherit; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='parent'><div class='child'></div>\
             <div class='rinh'></div></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let parent_el = body.elements().next().unwrap();
        let parent = compute_style(parent_el, &bs, sheets, 16.0, vp(), &[html_el, body]);
        let children: Vec<_> = parent_el.elements().collect();
        let anc = [html_el, body, parent_el];
        let child = compute_style(children[0], &parent, sheets, 16.0, vp(), &anc);
        let rinh = compute_style(children[1], &parent, sheets, 16.0, vp(), &anc);
        assert_eq!(parent.r, Some(5.0));
        assert_eq!(child.r, None, "r is not inherited");
        assert_eq!(rinh.r, Some(5.0), "explicit r: inherit copies parent");
    }

    #[test]
    fn r_property_values() {
        let css = "\
            .a { r: 3; } \
            .b { r: 4.5; } \
            .c { font-size: 10px; r: 1em; } \
            .d { r: 10px; } \
            .e { r: -1; } \
            .f { r: 12px; r: -2px; } \
            .g { r: auto; } \
            .h { r: 10%; } \
            .i { r: 0; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div><div class='i'></div>",
        );
        assert_eq!(st[0].r, Some(3.0));
        assert_eq!(st[1].r, Some(4.5));
        assert_eq!(st[2].r, Some(10.0));
        assert_eq!(st[3].r, Some(10.0));
        assert_eq!(st[4].r, None);
        assert_eq!(st[5].r, Some(12.0));
        assert_eq!(st[6].r, None);
        assert_eq!(st[7].r, None);
        assert_eq!(st[8].r, Some(0.0));
        assert_eq!(ComputedStyle::initial().r, None);
    }

    #[test]
    fn stroke_dasharray_dashoffset_inherit_and_wide_keywords() {
        let css = "\
            .parent { stroke-dasharray: 4 2; stroke-dashoffset: 7; r: 5; } \
            .child {} \
            .inh { stroke-dasharray: inherit; stroke-dashoffset: inherit; } \
            .ini { stroke-dasharray: initial; stroke-dashoffset: initial; } \
            .uns { stroke-dasharray: unset; stroke-dashoffset: unset; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='parent'><div class='child'></div>\
             <div class='inh'></div><div class='ini'></div><div class='uns'></div>\
             </div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let parent_el = body.elements().next().unwrap();
        let parent = compute_style(parent_el, &bs, sheets, 16.0, vp(), &[html_el, body]);
        let children: Vec<_> = parent_el.elements().collect();
        let anc = [html_el, body, parent_el];
        let child = compute_style(children[0], &parent, sheets, 16.0, vp(), &anc);
        let inh = compute_style(children[1], &parent, sheets, 16.0, vp(), &anc);
        let ini = compute_style(children[2], &parent, sheets, 16.0, vp(), &anc);
        let uns = compute_style(children[3], &parent, sheets, 16.0, vp(), &anc);

        assert_eq!(child.stroke_dasharray, Some(vec![4.0, 2.0]));
        assert_eq!(child.stroke_dashoffset, 7.0);
        assert_eq!(child.r, None);
        assert_eq!(inh.stroke_dasharray, Some(vec![4.0, 2.0]));
        assert_eq!(inh.stroke_dashoffset, 7.0);
        assert_eq!(uns.stroke_dasharray, Some(vec![4.0, 2.0]));
        assert_eq!(uns.stroke_dashoffset, 7.0);
        assert_eq!(ini.stroke_dasharray, None);
        assert_eq!(ini.stroke_dashoffset, 0.0);
    }

    #[test]
    fn svg_paint_vars_inline_important_and_supports() {
        let css = "\
            :root { --dash: 6 3; --off: -12px; --rad: 4.5; } \
            .a { stroke-dasharray: var(--dash); stroke-dashoffset: var(--off); r: var(--rad); } \
            .b { r: 2; } \
            .c { stroke-dasharray: 1 2 !important; } \
            .d { r: 2; } \
            @supports (stroke-dasharray: 12 900) { .sup1 { r: 1; } } \
            @supports (stroke-dasharray: none) { .sup2 { r: 1; } } \
            @supports (stroke-dasharray: 0 0) { .bad1 { r: 1; } } \
            @supports (stroke-dasharray: -1 2) { .bad2 { r: 1; } } \
            @supports (stroke-dashoffset: -920px) { .sup3 { r: 1; } } \
            @supports (stroke-dashoffset: 10) { .sup4 { r: 1; } } \
            @supports (stroke-dashoffset: none) { .bad3 { r: 1; } } \
            @supports (r: 4.5) { .sup5 { r: 1; } } \
            @supports (r: 10px) { .sup6 { r: 1; } } \
            @supports (r: -1) { .bad4 { r: 1; } } \
            @supports (r: 10%) { .bad5 { r: 1; } } \
            @supports (stroke-dasharray: var(--dash)) { .sup7 { r: 1; } }";
        let sheet = parse_stylesheet(css);
        let classes: Vec<String> = sheet
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes.join("."))
            .filter(|c| !c.is_empty())
            .collect();
        assert_eq!(
            classes,
            vec!["a", "b", "c", "d", "sup1", "sup2", "sup3", "sup4", "sup5", "sup6", "sup7"]
        );
        let css_only = css.split("@supports").next().unwrap();
        let st = styles_for(
            css_only,
            "<div class='a'></div>\
             <div class='b' style='r: 7 !important'></div>\
             <div class='c' style='stroke-dasharray: 9 9'></div>\
             <div class='d' style='r: var(--rad)'></div>",
        );
        assert_eq!(st[0].stroke_dasharray, Some(vec![6.0, 3.0]));
        assert_eq!(st[0].stroke_dashoffset, -12.0);
        assert_eq!(st[0].r, Some(4.5));
        assert_eq!(st[1].r, Some(7.0));
        assert_eq!(st[2].stroke_dasharray, Some(vec![1.0, 2.0]));
        assert_eq!(st[3].r, Some(4.5));
    }

    #[test]
    fn keyframes_parse_stroke_dashoffset_and_radius() {
        let css = "\
            @keyframes travel { 0% { stroke-dashoffset: 0 } 100% { stroke-dashoffset: -920px } } \
            @keyframes solderpulse { 0%, 100% { opacity: .4; r: 3 } 50% { opacity: 1; r: 4.5 } } \
            @keyframes bad { from { r: -2; stroke-dashoffset: none } to { r: 2em } }";
        let sheet = parse_stylesheet(css);
        let names: Vec<&str> = sheet.keyframes.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(names, vec!["travel", "solderpulse", "bad"]);
        let travel = &sheet.keyframes[0];
        assert_eq!(travel.frames[0].props.stroke_dashoffset, Some(0.0));
        assert_eq!(travel.frames[1].props.stroke_dashoffset, Some(-920.0));
        assert_eq!(travel.frames[0].props.r, None);
        let pulse = &sheet.keyframes[1];
        assert_eq!(pulse.frames.len(), 3);
        // Frames stay in authored rule order: 0%, 100%, then 50%.
        assert_eq!(pulse.frames[0].offset, 0.0);
        assert_eq!(pulse.frames[0].props.r, Some(3.0));
        assert_eq!(pulse.frames[1].offset, 1.0);
        assert_eq!(pulse.frames[1].props.r, Some(3.0));
        assert_eq!(pulse.frames[2].offset, 0.5);
        assert_eq!(pulse.frames[2].props.r, Some(4.5));
        assert_eq!(pulse.frames[2].props.opacity, Some(1.0));
        let bad = &sheet.keyframes[2];
        assert_eq!(bad.frames[0].props.r, None);
        assert_eq!(bad.frames[0].props.stroke_dashoffset, None);
        assert_eq!(bad.frames[1].props.r, Some(32.0), "em approximated at 16px in keyframes");
    }

    #[test]
    fn travel_animation_dashoffset_linear_and_infinite_wrap() {
        let css = "\
            @keyframes travel { 0% { stroke-dashoffset: 0 } 100% { stroke-dashoffset: -920px } } \
            .trace-pulse { stroke-dasharray: 12 900; animation: travel 7s linear infinite; } \
            .base { stroke-dashoffset: -100; }";
        let (sheet, st) = sheet_and_styles(
            css,
            "<div class='trace-pulse'></div><div class='base'></div>",
        );
        let sheets = std::slice::from_ref(&sheet);
        assert_eq!(st[0].stroke_dasharray, Some(vec![12.0, 900.0]));
        let dash = |t: f32| animated_paint_at(&st[0], sheets, t).stroke_dashoffset;
        assert!((dash(0.0) - 0.0).abs() < 1e-4);
        assert!((dash(3500.0) + 460.0).abs() < 1e-3, "halfway: {}", dash(3500.0));
        assert!((dash(7000.0) - 0.0).abs() < 1e-3, "wraps at 7s: {}", dash(7000.0));
        assert!((dash(10500.0) + 460.0).abs() < 1e-3, "wraps mid-iteration: {}", dash(10500.0));
        assert_eq!(animated_paint_at(&st[1], sheets, 1234.0).stroke_dashoffset, -100.0);
    }

    #[test]
    fn solderpulse_radius_and_opacity_per_segment_ease() {
        let css = "\
            @keyframes solderpulse { 0%, 100% { opacity: .4; r: 3 } 50% { opacity: 1; r: 4.5 } } \
            .solder-dot { animation: solderpulse 2.4s ease-in-out infinite; }";
        let (sheet, st) = sheet_and_styles(css, "<div class='solder-dot'></div>");
        let sheets = std::slice::from_ref(&sheet);
        let p0 = animated_paint_at(&st[0], sheets, 0.0);
        assert!((p0.opacity - 0.4).abs() < 1e-4);
        assert!((p0.r.unwrap() - 3.0).abs() < 1e-4);
        let p25 = animated_paint_at(&st[0], sheets, 600.0);
        assert!((p25.opacity - 0.7).abs() < 1e-3, "ease-in-out midpoint: {}", p25.opacity);
        assert!((p25.r.unwrap() - 3.75).abs() < 1e-3);
        let p50 = animated_paint_at(&st[0], sheets, 1200.0);
        assert!((p50.opacity - 1.0).abs() < 1e-4);
        assert!((p50.r.unwrap() - 4.5).abs() < 1e-4);
        let p75 = animated_paint_at(&st[0], sheets, 1800.0);
        assert!((p75.opacity - 0.7).abs() < 1e-3);
        assert!((p75.r.unwrap() - 3.75).abs() < 1e-3);
        let p100 = animated_paint_at(&st[0], sheets, 2400.0);
        assert!((p100.opacity - 0.4).abs() < 1e-4, "wraps at 2.4s");
        assert!((p100.r.unwrap() - 3.0).abs() < 1e-4);
    }

    #[test]
    fn cursor_blink_step_end_toggles_per_keyframe_segment() {
        let css = "\
            @keyframes blink { 50% { opacity: 0 } } \
            .cursor-blink { opacity: 1; animation: blink 1s step-end infinite; }";
        let (sheet, st) = sheet_and_styles(css, "<div class='cursor-blink'></div>");
        let sheets = std::slice::from_ref(&sheet);
        let op = |t: f32| animated_paint_at(&st[0], sheets, t).opacity;
        assert_eq!(op(0.0), 1.0);
        assert_eq!(op(250.0), 1.0, "0..50% holds start opacity");
        assert_eq!(op(500.0), 0.0, "at 50% keyframe");
        assert_eq!(op(750.0), 0.0, "50..100% holds 0");
        assert_eq!(op(1000.0), 1.0, "wraps at 1s");
        assert_eq!(op(1250.0), 1.0);
        assert_eq!(op(1500.0), 0.0);
        let (o, _) = animated_style_at(&st[0], sheets, 750.0);
        assert_eq!(o, 0.0);
    }

    #[test]
    fn animated_paint_base_property_isolation_and_later_override() {
        let css = "\
            @keyframes move { from { stroke-dashoffset: 0 } to { stroke-dashoffset: -100 } } \
            @keyframes grow { from { r: 2 } to { r: 4 } } \
            @keyframes override { from { stroke-dashoffset: 10 } to { stroke-dashoffset: 20 } } \
            .plain { opacity: .6; transform: translateY(4px); stroke-dashoffset: -12; r: 5; } \
            .iso { stroke-dashoffset: 50; r: 1; animation: move 1s linear, grow 1s linear; } \
            .later { animation: move 1s linear, override 1s linear; }";
        let (sheet, st) = sheet_and_styles(
            css,
            "<div class='plain'></div><div class='iso'></div><div class='later'></div>",
        );
        let sheets = std::slice::from_ref(&sheet);
        let plain = animated_paint_at(&st[0], sheets, 500.0);
        assert_eq!(
            plain,
            AnimatedPaint {
                opacity: 0.6,
                transform: st[0].transform,
                stroke_dashoffset: -12.0,
                r: Some(5.0),
                background_pos_x_pct: None,
                background_pos_y_pct: None,
            }
        );
        let (o, t) = animated_style_at(&st[0], sheets, 500.0);
        assert_eq!((o, t), (plain.opacity, plain.transform));

        let iso = animated_paint_at(&st[1], sheets, 500.0);
        assert!((iso.stroke_dashoffset + 50.0).abs() < 1e-4);
        assert_eq!(iso.r, Some(3.0));
        assert_eq!(iso.opacity, 1.0);
        assert_eq!(iso.transform, Transform2D::default());

        let later = animated_paint_at(&st[2], sheets, 500.0);
        assert!((later.stroke_dashoffset - 15.0).abs() < 1e-4, "later animation wins: {}", later.stroke_dashoffset);
        assert_eq!(later.r, None);
    }

    #[test]
    fn keyframe_dashoffset_implicit_endpoints_use_base_value() {
        let css = "\
            @keyframes mid { 50% { stroke-dashoffset: -30 } } \
            .k { stroke-dashoffset: -10; animation: mid 1s linear infinite; }";
        let (sheet, st) = sheet_and_styles(css, "<div class='k'></div>");
        let sheets = std::slice::from_ref(&sheet);
        let d = |t: f32| animated_paint_at(&st[0], sheets, t).stroke_dashoffset;
        assert!((d(0.0) + 10.0).abs() < 1e-4);
        assert!((d(250.0) + 20.0).abs() < 1e-3);
        assert!((d(500.0) + 30.0).abs() < 1e-4);
        assert!((d(750.0) + 20.0).abs() < 1e-3);
        assert!((d(1000.0) + 10.0).abs() < 1e-4);
    }

    #[test]
    fn animated_style_per_segment_cubic_bezier_timing() {
        let css = "\
            @keyframes segs { 0% { transform: translateX(0) } 50% { transform: translateX(100px) } 100% { transform: translateX(200px) } } \
            .seg { animation: segs 1s cubic-bezier(.22,1,.36,1); }";
        let (sheet, st) = sheet_and_styles(css, "<div class='seg'></div>");
        let sheets = std::slice::from_ref(&sheet);
        let cb = TimingFunction::CubicBezier(0.22, 1.0, 0.36, 1.0);
        let k = timing_sample(cb, 0.5);
        let x = |t: f32| animated_style_at(&st[0], sheets, t).1.translate_x_px;
        assert!((x(250.0) - 100.0 * k).abs() < 1e-3, "first segment eased: {}", x(250.0));
        assert!((x(750.0) - (100.0 + 100.0 * k)).abs() < 1e-3, "second segment eased: {}", x(750.0));
        assert_eq!(x(500.0), 100.0);
    }

    #[test]
    fn box_shadow_single_defaults_units_and_color_positions() {
        let css = "\
            .a { color: #112233; box-shadow: 2px 3px 4px 5px #00ff00; } \
            .b { color: #112233; box-shadow: 10px -5px; } \
            .c { font-size: 10px; color: #000000; box-shadow: 1em 2rem 3em 4px blue; } \
            .d { color: #112233; box-shadow: red 0 0 5px; } \
            .e { color: #112233; box-shadow: 0 0 5px #ff00ff; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div>",
        );
        assert_eq!(
            st[0].box_shadows,
            vec![BoxShadow {
                offset_x: 2.0,
                offset_y: 3.0,
                blur: 4.0,
                spread: 5.0,
                color: Color::rgb(0, 255, 0),
                inset: false,
            }]
        );
        assert_eq!(
            st[1].box_shadows,
            vec![BoxShadow {
                offset_x: 10.0,
                offset_y: -5.0,
                blur: 0.0,
                spread: 0.0,
                color: Color::rgb(0x11, 0x22, 0x33),
                inset: false,
            }]
        );
        assert_eq!(
            st[2].box_shadows,
            vec![BoxShadow {
                offset_x: 10.0,
                offset_y: 32.0,
                blur: 30.0,
                spread: 4.0,
                color: Color::rgb(0, 0, 255),
                inset: false,
            }]
        );
        assert_eq!(st[3].box_shadows[0].color, Color::rgb(255, 0, 0));
        assert_eq!(st[3].box_shadows[0].blur, 5.0);
        assert_eq!(st[4].box_shadows[0].color, Color::rgb(255, 0, 255));
        assert_eq!(ComputedStyle::initial().box_shadows, Vec::new());
    }

    #[test]
    fn box_shadow_inset_blur_clamp_and_negative_spread() {
        let css = "\
            .a { box-shadow: inset 0 0 20px rgba(0, 0, 0, .5); } \
            .b { box-shadow: 0 0 20px -5px rgba(255, 0, 0, .5); } \
            .c { box-shadow: 2px 3px -5px 1px red; } \
            .d { box-shadow: 0 0 20px #ff0000 inset; } \
            .e { box-shadow: 0 0 -8px -3px blue; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div>",
        );
        assert_eq!(
            st[0].box_shadows,
            vec![BoxShadow {
                offset_x: 0.0,
                offset_y: 0.0,
                blur: 20.0,
                spread: 0.0,
                color: Color::rgba(0, 0, 0, 128),
                inset: true,
            }]
        );
        assert_eq!(st[1].box_shadows[0].blur, 20.0);
        assert_eq!(st[1].box_shadows[0].spread, -5.0);
        assert_eq!(st[1].box_shadows[0].color, Color::rgba(255, 0, 0, 128));
        assert_eq!(st[2].box_shadows[0].blur, 0.0, "negative blur clamps to 0");
        assert_eq!(st[2].box_shadows[0].spread, 1.0);
        assert!(st[3].box_shadows[0].inset);
        assert_eq!(st[3].box_shadows[0].color, Color::rgb(255, 0, 0));
        assert_eq!(st[4].box_shadows[0].blur, 0.0);
        assert_eq!(st[4].box_shadows[0].spread, -3.0);
    }

    #[test]
    fn box_shadow_multiple_invalid_skipped_none_and_all_invalid_keep() {
        let css = "\
            .a { box-shadow: 0 0 20px rgba(1, 2, 3, .5), inset 1px 2px 3px 4px #abcdef; } \
            .b { box-shadow: 0 0 2px red, bogus, 1px 1px blue; } \
            .c { box-shadow: 0 0 2px red; box-shadow: bogus; } \
            .d { box-shadow: 0 0 2px red; box-shadow: none; } \
            .e { box-shadow: NONE; } \
            .f { box-shadow: 0 0 2px red, nope, 1px blue; } \
            .g { box-shadow: 0 0 15; } \
            .h { box-shadow: 0 0 50% red; } \
            .i { box-shadow: 0 0 2px red, 1px 1px blue; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div><div class='i'></div>",
        );
        assert_eq!(st[0].box_shadows.len(), 2);
        assert_eq!(st[0].box_shadows[0].color, Color::rgba(1, 2, 3, 128));
        assert!(!st[0].box_shadows[0].inset);
        assert!(st[0].box_shadows[1].inset);
        assert_eq!(st[0].box_shadows[1].spread, 4.0);
        assert_eq!(st[1].box_shadows.len(), 2);
        assert_eq!(st[1].box_shadows[0].color, Color::rgb(255, 0, 0));
        assert_eq!(st[1].box_shadows[1].color, Color::rgb(0, 0, 255));
        assert_eq!(st[1].box_shadows[1].offset_x, 1.0);
        assert_eq!(st[1].box_shadows[1].offset_y, 1.0);
        // Invalid declarations preserve previous values.
        assert_eq!(st[2].box_shadows.len(), 1);
        assert_eq!(st[2].box_shadows[0].color, Color::rgb(255, 0, 0));
        assert_eq!(st[3].box_shadows, Vec::new());
        assert_eq!(st[4].box_shadows, Vec::new());
        assert_eq!(st[5].box_shadows.len(), 1);
        assert_eq!(st[5].box_shadows[0].color, Color::rgb(255, 0, 0));
        // Unitless nonzero, percentages and too few lengths are invalid.
        assert_eq!(st[6].box_shadows, Vec::new());
        assert_eq!(st[7].box_shadows, Vec::new());
        assert_eq!(st[8].box_shadows.len(), 2);
    }

    #[test]
    fn box_shadow_vars_inline_important_and_wide_keywords() {
        let css = "\
            :root { --glow: 0 0 20px rgba(232, 255, 61, .6); } \
            .a { box-shadow: var(--glow); } \
            .b { box-shadow: 0 0 2px red !important; } \
            .c { box-shadow: 0 0 2px red; } \
            .d { box-shadow: 0 0 2px red; box-shadow: initial; } \
            .e { box-shadow: 0 0 2px red; box-shadow: unset; }";
        let st = styles_for(
            css,
            "<div class='a'></div>\
             <div class='b' style='box-shadow: 0 0 3px blue'></div>\
             <div class='c' style='box-shadow: 0 0 3px blue !important'></div>\
             <div class='d'></div><div class='e'></div>",
        );
        assert_eq!(st[0].box_shadows.len(), 1);
        assert_eq!(st[0].box_shadows[0].blur, 20.0);
        assert_eq!(st[0].box_shadows[0].color, Color::rgba(232, 255, 61, 153));
        assert_eq!(st[1].box_shadows[0].color, Color::rgb(255, 0, 0));
        assert_eq!(st[1].box_shadows[0].blur, 2.0);
        assert_eq!(st[2].box_shadows[0].color, Color::rgb(0, 0, 255));
        assert_eq!(st[2].box_shadows[0].blur, 3.0);
        assert_eq!(st[3].box_shadows, Vec::new());
        assert_eq!(st[4].box_shadows, Vec::new());
    }

    #[test]
    fn box_shadow_not_inherited_but_explicit_inherit_copies_parent() {
        let css = "\
            .parent { box-shadow: 0 0 2px red; } \
            .child {} \
            .inh { box-shadow: inherit; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='parent'><div class='child'></div>\
             <div class='inh'></div></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let parent_el = body.elements().next().unwrap();
        let parent = compute_style(parent_el, &bs, sheets, 16.0, vp(), &[html_el, body]);
        let children: Vec<_> = parent_el.elements().collect();
        let anc = [html_el, body, parent_el];
        let child = compute_style(children[0], &parent, sheets, 16.0, vp(), &anc);
        let inh = compute_style(children[1], &parent, sheets, 16.0, vp(), &anc);
        assert_eq!(parent.box_shadows.len(), 1);
        assert_eq!(child.box_shadows, Vec::new());
        assert_eq!(inh.box_shadows, parent.box_shadows);
    }

    #[test]
    fn text_shadow_parse_target_multiple_defaults_units_and_clamp() {
        let css = "\
            .face { color: #e8ff3d; text-shadow: 0 0 30px rgba(232, 255, 61, .6), 0 0 60px rgba(255, 46, 151, .3); } \
            .b { color: #112233; text-shadow: 1px -2px; } \
            .c { font-size: 10px; color: #000000; text-shadow: 1em 1em 2em blue; } \
            .d { text-shadow: 0 0 -5px red; } \
            .e { text-shadow: 0 0 5px blue; } \
            .f { text-shadow: red 0 0 5px; }";
        let st = styles_for(
            css,
            "<div class='face'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>",
        );
        assert_eq!(st[0].text_shadows.len(), 2);
        assert_eq!(
            st[0].text_shadows[0],
            TextShadow {
                offset_x: 0.0,
                offset_y: 0.0,
                blur: 30.0,
                color: Color::rgba(232, 255, 61, 153),
            }
        );
        assert_eq!(
            st[0].text_shadows[1],
            TextShadow {
                offset_x: 0.0,
                offset_y: 0.0,
                blur: 60.0,
                color: Color::rgba(255, 46, 151, 77),
            }
        );
        assert_eq!(
            st[1].text_shadows[0],
            TextShadow {
                offset_x: 1.0,
                offset_y: -2.0,
                blur: 0.0,
                color: Color::rgb(0x11, 0x22, 0x33),
            }
        );
        assert_eq!(
            st[2].text_shadows[0],
            TextShadow {
                offset_x: 10.0,
                offset_y: 10.0,
                blur: 20.0,
                color: Color::rgb(0, 0, 255),
            }
        );
        assert_eq!(st[3].text_shadows[0].blur, 0.0);
        assert_eq!(st[4].text_shadows[0].color, Color::rgb(0, 0, 255));
        assert_eq!(st[5].text_shadows[0].color, Color::rgb(255, 0, 0));
        assert_eq!(ComputedStyle::initial().text_shadows, Vec::new());
    }

    #[test]
    fn text_shadow_none_invalid_inset_and_all_invalid_keeps_previous() {
        let css = "\
            .a { text-shadow: 0 0 2px red, 1px 1px 2px blue; text-shadow: none; } \
            .b { text-shadow: NONE; } \
            .c { text-shadow: 0 0 2px red; text-shadow: bogus; } \
            .d { text-shadow: 0 0 5px 2px red; } \
            .e { text-shadow: inset 0 0 5px red; } \
            .f { text-shadow: 0 0 5px 1px 2px red; } \
            .g { text-shadow: 0 0 10% red; } \
            .h { text-shadow: 0 0 2px red, bogus, 1px 1px blue; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div>",
        );
        assert_eq!(st[0].text_shadows, Vec::new());
        assert_eq!(st[1].text_shadows, Vec::new());
        assert_eq!(st[2].text_shadows.len(), 1);
        assert_eq!(st[2].text_shadows[0].color, Color::rgb(255, 0, 0));
        assert_eq!(st[3].text_shadows, Vec::new());
        assert_eq!(st[4].text_shadows, Vec::new());
        assert_eq!(st[5].text_shadows, Vec::new());
        assert_eq!(st[6].text_shadows, Vec::new());
        assert_eq!(st[7].text_shadows.len(), 2);
        assert_eq!(st[7].text_shadows[0].color, Color::rgb(255, 0, 0));
        assert_eq!(st[7].text_shadows[1].color, Color::rgb(0, 0, 255));
    }

    #[test]
    fn text_shadow_is_inherited_overrides_and_wide_keywords() {
        let css = "\
            .parent { color: #00ff00; text-shadow: 0 0 5px; } \
            .child {} \
            .override { text-shadow: 1px 1px blue; } \
            .cleared { text-shadow: none; } \
            .inh { text-shadow: inherit; } \
            .ini { text-shadow: initial; } \
            .uns { text-shadow: unset; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='parent'><div class='child'></div>\
             <div class='override'></div><div class='cleared'></div>\
             <div class='inh'></div><div class='ini'></div><div class='uns'></div>\
             </div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let parent_el = body.elements().next().unwrap();
        let parent = compute_style(parent_el, &bs, sheets, 16.0, vp(), &[html_el, body]);
        let children: Vec<_> = parent_el.elements().collect();
        let anc = [html_el, body, parent_el];
        let child = compute_style(children[0], &parent, sheets, 16.0, vp(), &anc);
        let over = compute_style(children[1], &parent, sheets, 16.0, vp(), &anc);
        let cleared = compute_style(children[2], &parent, sheets, 16.0, vp(), &anc);
        let inh = compute_style(children[3], &parent, sheets, 16.0, vp(), &anc);
        let ini = compute_style(children[4], &parent, sheets, 16.0, vp(), &anc);
        let uns = compute_style(children[5], &parent, sheets, 16.0, vp(), &anc);

        let expected = TextShadow {
            offset_x: 0.0,
            offset_y: 0.0,
            blur: 5.0,
            color: Color::rgb(0, 255, 0),
        };
        assert_eq!(parent.text_shadows, vec![expected]);
        assert_eq!(child.text_shadows, vec![expected], "inherited computed color");
        assert_eq!(over.text_shadows[0].color, Color::rgb(0, 0, 255));
        assert_eq!(cleared.text_shadows, Vec::new());
        assert_eq!(inh.text_shadows, vec![expected]);
        assert_eq!(ini.text_shadows, Vec::new());
        assert_eq!(uns.text_shadows, vec![expected], "unset inherits");
    }

    #[test]
    fn filter_drop_shadow_valid_units_clamp_and_other_functions() {
        let css = "\
            .a { color: #123456; filter: drop-shadow(0 0 26px rgba(255, 46, 151, .35)); } \
            .b { filter: blur(2px) drop-shadow(1px 2px 3px red) brightness(1.2); } \
            .c { color: #123456; filter: drop-shadow(1px 2px) drop-shadow(4px 5px 6px blue); } \
            .d { font-size: 10px; filter: drop-shadow(1em 2rem 3px red); } \
            .e { filter: drop-shadow(0 0 -4px blue); } \
            .f { color: #123456; filter: drop-shadow(0 0); } \
            .g { -webkit-filter: drop-shadow(0 0 10px #ff00ff); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div>",
        );
        assert_eq!(
            st[0].drop_shadow,
            Some(TextShadow {
                offset_x: 0.0,
                offset_y: 0.0,
                blur: 26.0,
                color: Color::rgba(255, 46, 151, 89),
            })
        );
        assert_eq!(
            st[1].drop_shadow,
            Some(TextShadow {
                offset_x: 1.0,
                offset_y: 2.0,
                blur: 3.0,
                color: Color::rgb(255, 0, 0),
            })
        );
        // First drop-shadow in the filter list is stored.
        assert_eq!(
            st[2].drop_shadow,
            Some(TextShadow {
                offset_x: 1.0,
                offset_y: 2.0,
                blur: 0.0,
                color: Color::rgb(0x12, 0x34, 0x56),
            })
        );
        assert_eq!(
            st[3].drop_shadow,
            Some(TextShadow {
                offset_x: 10.0,
                offset_y: 32.0,
                blur: 3.0,
                color: Color::rgb(255, 0, 0),
            })
        );
        assert_eq!(st[4].drop_shadow.unwrap().blur, 0.0);
        assert_eq!(st[5].drop_shadow.unwrap().blur, 0.0);
        assert_eq!(st[6].drop_shadow.unwrap().color, Color::rgb(255, 0, 255));
        assert_eq!(ComputedStyle::initial().drop_shadow, None);
    }

    #[test]
    fn filter_none_invalid_and_webkit_alias_behavior() {
        let css = "\
            .a { filter: drop-shadow(0 0 2px red); filter: none; } \
            .b { filter: drop-shadow(0 0 2px red); filter: drop-shadow(bogus); } \
            .c { filter: drop-shadow(0 0 2px red); filter: bogus; } \
            .d { filter: drop-shadow(0 0 2px red); filter: drop-shadow(1px 2px 3px 4px blue); } \
            .e { filter: drop-shadow(0 0 2px red); filter: blur(2px) brightness(1.2); } \
            .f { filter: drop-shadow(5px); } \
            .g { -webkit-filter: drop-shadow(1px 2px 3px blue); } \
            .h { -webkit-filter: drop-shadow(0 0 2px red); filter: none; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div>",
        );
        assert_eq!(st[0].drop_shadow, None);
        assert_eq!(st[1].drop_shadow.unwrap().color, Color::rgb(255, 0, 0));
        assert_eq!(st[2].drop_shadow.unwrap().color, Color::rgb(255, 0, 0));
        assert_eq!(st[3].drop_shadow.unwrap().color, Color::rgb(255, 0, 0));
        assert_eq!(st[4].drop_shadow, None, "valid filter without drop-shadow clears");
        assert_eq!(st[5].drop_shadow, None);
        assert_eq!(st[6].drop_shadow.unwrap().blur, 3.0);
        assert_eq!(st[7].drop_shadow, None);
    }

    #[test]
    fn filter_vars_inline_important_and_non_inheritance() {
        let css = "\
            :root { --f: drop-shadow(0 0 8px #00ff00); } \
            .a { filter: var(--f); } \
            .b { filter: drop-shadow(0 0 2px red) !important; } \
            .c { filter: drop-shadow(0 0 2px red); filter: initial; } \
            .d { filter: drop-shadow(0 0 2px red); filter: unset; } \
            .parent { filter: drop-shadow(0 0 5px red); } \
            .child {} \
            .inh { filter: inherit; }";
        let sheet = parse_stylesheet(css);
        let st = styles_for(
            ":root { --f: drop-shadow(0 0 8px #00ff00); } .a { filter: var(--f); } \
             .b { filter: drop-shadow(0 0 2px red) !important; } \
             .c { filter: drop-shadow(0 0 2px red); filter: initial; } \
             .d { filter: drop-shadow(0 0 2px red); filter: unset; }",
            "<div class='a'></div>\
             <div class='b' style='filter: none'></div>\
             <div class='c'></div><div class='d'></div>",
        );
        assert_eq!(st[0].drop_shadow.unwrap().color, Color::rgb(0, 255, 0));
        assert_eq!(st[0].drop_shadow.unwrap().blur, 8.0);
        assert_eq!(st[1].drop_shadow.unwrap().color, Color::rgb(255, 0, 0));
        assert_eq!(st[2].drop_shadow, None);
        assert_eq!(st[3].drop_shadow, None);

        let doc = html::parse(
            "<html><body><div class='parent'><div class='child'></div>\
             <div class='inh'></div></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let initial = ComputedStyle::initial();
        let hs = compute_style(html_el, &initial, sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let parent_el = body.elements().next().unwrap();
        let parent = compute_style(parent_el, &bs, sheets, 16.0, vp(), &[html_el, body]);
        let children: Vec<_> = parent_el.elements().collect();
        let anc = [html_el, body, parent_el];
        let child = compute_style(children[0], &parent, sheets, 16.0, vp(), &anc);
        let inh = compute_style(children[1], &parent, sheets, 16.0, vp(), &anc);
        assert!(parent.drop_shadow.is_some());
        assert_eq!(child.drop_shadow, None, "filter/drop-shadow is not inherited");
        assert_eq!(inh.drop_shadow, parent.drop_shadow);
    }

    #[test]
    fn shadows_and_filter_currentcolor_resolution_preserves_alpha() {
        let css = "\
            .a { color: rgb(1, 2, 3); box-shadow: 0 0 5px currentColor; } \
            .b { color: rgba(10, 20, 30, .5); box-shadow: 0 0 5px currentColor; } \
            .c { color: #ff0000; text-shadow: 0 0 5px currentcolor; } \
            .d { color: #00ff00; filter: drop-shadow(0 0 5px currentColor); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div><div class='d'></div>",
        );
        assert_eq!(st[0].box_shadows[0].color, Color::rgb(1, 2, 3));
        assert_eq!(st[1].box_shadows[0].color, Color::rgba(10, 20, 30, 128));
        assert_eq!(st[2].text_shadows[0].color, Color::rgb(255, 0, 0));
        assert_eq!(st[3].drop_shadow.unwrap().color, Color::rgb(0, 255, 0));
    }

    #[test]
    fn supports_conditions_shadow_filter_and_drop_shadow() {
        let css = "\
            @supports (box-shadow: 0 0 20px rgba(0, 0, 0, .5)) { .a { color: red; } } \
            @supports (box-shadow: none) { .b { color: red; } } \
            @supports (box-shadow: bogus) { .bad1 { color: red; } } \
            @supports (text-shadow: 0 0 30px red) { .c { color: red; } } \
            @supports (text-shadow: 0 0 5px 2px red) { .bad2 { color: red; } } \
            @supports (filter: drop-shadow(0 0 26px red)) { .d { color: red; } } \
            @supports (filter: blur(2px)) { .e { color: red; } } \
            @supports (filter: none) { .f { color: red; } } \
            @supports (filter: drop-shadow(bogus)) { .bad3 { color: red; } } \
            @supports (filter: bogus) { .bad4 { color: red; } } \
            @supports (-webkit-filter: drop-shadow(0 0 5px red)) { .g { color: red; } } \
            @supports (drop-shadow: 0 0 5px red) { .h { color: red; } } \
            @supports (box-shadow: var(--glow)) { .i { color: red; } }";
        let sheet = parse_stylesheet(css);
        let classes: Vec<String> = sheet
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes.join("."))
            .filter(|c| !c.is_empty())
            .collect();
        assert_eq!(
            classes,
            vec!["a", "b", "c", "d", "e", "f", "g", "h", "i"]
        );
    }

    #[test]
    fn glow_css_target_rules_parse() {
        let css = "\
            @keyframes travel { 0% { stroke-dashoffset: 0 } 100% { stroke-dashoffset: -920px } } \
            .pill { box-shadow: 0 0 20px rgba(232, 255, 61, .6), inset 0 0 20px rgba(255, 46, 151, .3); } \
            .face { color: #e8ff3d; text-shadow: 0 0 30px rgba(232, 255, 61, .6), 0 0 60px rgba(255, 46, 151, .3); } \
            h1 { filter: drop-shadow(0 0 26px rgba(255, 46, 151, .35)); }";
        let st = styles_for(
            css,
            "<div class='pill'></div><div class='face'></div><h1>x</h1>",
        );
        assert_eq!(st[0].box_shadows.len(), 2);
        assert_eq!(st[0].box_shadows[0].blur, 20.0);
        assert!(!st[0].box_shadows[0].inset);
        assert_eq!(st[0].box_shadows[0].color, Color::rgba(232, 255, 61, 153));
        assert!(st[0].box_shadows[1].inset);
        assert_eq!(st[0].box_shadows[1].color, Color::rgba(255, 46, 151, 77));
        assert_eq!(st[1].text_shadows.len(), 2);
        assert_eq!(st[1].text_shadows[0].blur, 30.0);
        assert_eq!(st[1].text_shadows[1].blur, 60.0);
        let drop = st[2].drop_shadow.unwrap();
        assert_eq!(drop.blur, 26.0);
        assert_eq!(drop.color, Color::rgba(255, 46, 151, 89));
    }

    #[test]
    fn background_size_percent_one_and_two_values() {
        let css = "\
            .one { background-size: 300%; } \
            .two { background-size: 300% 100%; } \
            .frac { background-size: 50% 25%; } \
            .zero { background-size: 0% 100%; } \
            .cover { background-size: cover; } \
            .contain { background-size: contain; } \
            .auto { background-size: auto; } \
            .mixed { background-size: 50% auto; } \
            .negative { background-size: -10% 50%; }";
        let st = styles_for(
            css,
            "<div class='one'></div><div class='two'></div><div class='frac'></div>\
             <div class='zero'></div><div class='cover'></div><div class='contain'></div>\
             <div class='auto'></div><div class='mixed'></div><div class='negative'></div>",
        );
        assert_eq!(st[0].background_size, BackgroundSize::Percent(300.0, 100.0));
        assert_eq!(st[1].background_size, BackgroundSize::Percent(300.0, 100.0));
        assert_eq!(st[2].background_size, BackgroundSize::Percent(50.0, 25.0));
        assert_eq!(st[3].background_size, BackgroundSize::Percent(0.0, 100.0));
        assert_eq!(st[4].background_size, BackgroundSize::Cover);
        assert_eq!(st[5].background_size, BackgroundSize::Contain);
        assert_eq!(st[6].background_size, BackgroundSize::Auto);
        // Mixed percent/auto keeps legacy Auto fallback behavior.
        assert_eq!(st[7].background_size, BackgroundSize::Auto);
        assert_eq!(st[8].background_size, BackgroundSize::Auto);
    }

    #[test]
    fn background_size_percent_layers_shorthand_and_legacy_mirror() {
        let css = "\
            .multi { background-image: url(a.png), linear-gradient(red, blue); \
                     background-size: 300% 100%, 50% 50%; } \
            .multi2 { background-image: linear-gradient(red, blue), url(b.png); \
                      background-size: 50% 50%, 300% 100%; } \
            .grad { background: linear-gradient(100deg, red 0%, blue 100%) 0% 50% / 300% 100% no-repeat; } \
            .legacy { background-image: linear-gradient(red, blue); background-size: 300% 100%; }";
        let st = styles_for(
            css,
            "<div class='multi'></div><div class='multi2'></div>\
             <div class='grad'></div><div class='legacy'></div>",
        );
        assert_eq!(st[0].background_layers.len(), 2);
        assert_eq!(
            st[0].background_layers[0].size,
            BackgroundSize::Percent(300.0, 100.0)
        );
        assert_eq!(
            st[0].background_layers[1].size,
            BackgroundSize::Percent(50.0, 50.0)
        );
        assert_eq!(st[0].background_size, BackgroundSize::Percent(300.0, 100.0));

        assert_eq!(st[1].background_layers.len(), 2);
        assert_eq!(
            st[1].background_layers[0].size,
            BackgroundSize::Percent(50.0, 50.0)
        );
        assert_eq!(
            st[1].background_layers[1].size,
            BackgroundSize::Percent(300.0, 100.0)
        );
        assert_eq!(st[1].background_size, BackgroundSize::Percent(300.0, 100.0));

        assert_eq!(st[2].background_layers.len(), 1);
        assert_eq!(
            st[2].background_layers[0].size,
            BackgroundSize::Percent(300.0, 100.0)
        );
        assert_eq!(
            st[2].background_layers[0].position,
            (Length::Percent(0.0), Length::Percent(50.0))
        );
        assert_eq!(st[2].background_size, BackgroundSize::Percent(300.0, 100.0));
        assert_eq!(
            st[2].background_position,
            (Length::Percent(0.0), Length::Percent(50.0))
        );

        assert_eq!(st[3].background_size, BackgroundSize::Percent(300.0, 100.0));
    }

    #[test]
    fn background_position_percent_longhand_and_shorthand() {
        let css = "\
            .a { background-position: 0% 50%; } \
            .b { background-image: url(x.png); background-position: 25% 75%; background-size: 300% 100%; } \
            .c { background: linear-gradient(red, blue) 100% 0% / 300% 100%; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>",
        );
        assert_eq!(
            st[0].background_position,
            (Length::Percent(0.0), Length::Percent(50.0))
        );
        assert_eq!(
            st[1].background_position,
            (Length::Percent(25.0), Length::Percent(75.0))
        );
        assert_eq!(st[1].background_size, BackgroundSize::Percent(300.0, 100.0));
        assert_eq!(
            st[2].background_position,
            (Length::Percent(100.0), Length::Percent(0.0))
        );
        assert_eq!(st[2].background_size, BackgroundSize::Percent(300.0, 100.0));
    }

    #[test]
    fn keyframes_parse_background_position_percent_and_keywords() {
        let css = "\
            @keyframes gp { 0%, 100% { background-position: 0% 50% } 50% { background-position: 100% 50% } } \
            @keyframes kw { from { background-position: center } to { background-position: right bottom } } \
            @keyframes one { 0% { background-position: 25% } 100% { background-position: top } } \
            @keyframes swap { from { background-position: center right } to { background-position: left top } }";
        let sheet = parse_stylesheet(css);
        let names: Vec<&str> = sheet.keyframes.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(names, vec!["gp", "kw", "one", "swap"]);
        let gp = &sheet.keyframes[0];
        assert_eq!(gp.frames.len(), 3);
        assert_eq!(gp.frames[0].offset, 0.0);
        assert_eq!(gp.frames[0].props.background_pos_x_pct, Some(0.0));
        assert_eq!(gp.frames[0].props.background_pos_y_pct, Some(50.0));
        assert_eq!(gp.frames[1].offset, 1.0);
        assert_eq!(gp.frames[1].props.background_pos_x_pct, Some(0.0));
        assert_eq!(gp.frames[1].props.background_pos_y_pct, Some(50.0));
        assert_eq!(gp.frames[2].offset, 0.5);
        assert_eq!(gp.frames[2].props.background_pos_x_pct, Some(100.0));
        assert_eq!(gp.frames[2].props.background_pos_y_pct, Some(50.0));

        let kw = &sheet.keyframes[1];
        assert_eq!(kw.frames[0].props.background_pos_x_pct, Some(50.0));
        assert_eq!(kw.frames[0].props.background_pos_y_pct, Some(50.0));
        assert_eq!(kw.frames[1].props.background_pos_x_pct, Some(100.0));
        assert_eq!(kw.frames[1].props.background_pos_y_pct, Some(100.0));

        let one = &sheet.keyframes[2];
        assert_eq!(one.frames[0].props.background_pos_x_pct, Some(25.0));
        assert_eq!(one.frames[0].props.background_pos_y_pct, Some(50.0));
        assert_eq!(one.frames[1].props.background_pos_x_pct, Some(50.0));
        assert_eq!(one.frames[1].props.background_pos_y_pct, Some(0.0));

        let swap = &sheet.keyframes[3];
        assert_eq!(swap.frames[0].props.background_pos_x_pct, Some(100.0));
        assert_eq!(swap.frames[0].props.background_pos_y_pct, Some(50.0));
        assert_eq!(swap.frames[1].props.background_pos_x_pct, Some(0.0));
        assert_eq!(swap.frames[1].props.background_pos_y_pct, Some(0.0));
    }

    #[test]
    fn keyframes_parse_background_position_invalid_px_and_unclamped() {
        let css = "\
            @keyframes px { 0% { background-position: 10px 20px } 100% { background-position: 10px 50% } } \
            @keyframes raw { 0% { background-position: 150% -10% } 100% { background-position: 0% 100% } } \
            @keyframes bad { 0% { background-position: bogus } 100% { background-position: 10% 20% 30% } }";
        let sheet = parse_stylesheet(css);
        let px = &sheet.keyframes[0];
        assert_eq!(px.frames.len(), 2);
        assert_eq!(px.frames[0].props.background_pos_x_pct, None);
        assert_eq!(px.frames[0].props.background_pos_y_pct, None);
        assert_eq!(px.frames[1].props.background_pos_x_pct, None);
        assert_eq!(px.frames[1].props.background_pos_y_pct, None);

        let raw = &sheet.keyframes[1];
        assert_eq!(raw.frames[0].props.background_pos_x_pct, Some(150.0));
        assert_eq!(raw.frames[0].props.background_pos_y_pct, Some(-10.0));
        assert_eq!(raw.frames[1].props.background_pos_x_pct, Some(0.0));
        assert_eq!(raw.frames[1].props.background_pos_y_pct, Some(100.0));

        let bad = &sheet.keyframes[2];
        assert_eq!(bad.frames[0].props.background_pos_x_pct, None);
        assert_eq!(bad.frames[0].props.background_pos_y_pct, None);
        assert_eq!(bad.frames[1].props.background_pos_x_pct, None);
        assert_eq!(bad.frames[1].props.background_pos_y_pct, None);
    }

    #[test]
    fn gradientshift_target_background_and_animation_values() {
        let css = "\
            @keyframes gradientshift { \
              0%, 100% { background-position: 0% 50% } \
              50% { background-position: 100% 50% } \
            } \
            .h1 { \
              background: linear-gradient(100deg, magenta 0%, #b0ff00 35%, cyan 65%, violet 100%); \
              background-size: 300% 100%; background-clip: text; \
              animation: gradientshift 6s ease-in-out infinite; \
            }";
        let (sheet, st) = sheet_and_styles(css, "<div class='h1'></div>");
        let sheets = std::slice::from_ref(&sheet);
        assert_eq!(st[0].background_size, BackgroundSize::Percent(300.0, 100.0));
        assert!(st[0].background_clip_text);
        assert_eq!(st[0].background_layers.len(), 1);
        assert_eq!(
            st[0].background_layers[0].size,
            BackgroundSize::Percent(300.0, 100.0)
        );
        assert_eq!(st[0].animations.len(), 1);
        assert_eq!(st[0].animations[0].name, "gradientshift");
        assert_eq!(st[0].animations[0].timing, TimingFunction::EaseInOut);
        assert!(st[0].animations[0].iteration_count.is_infinite());

        let at = |t: f32| animated_paint_at(&st[0], sheets, t);
        let p0 = at(0.0);
        assert_eq!(p0.background_pos_x_pct, Some(0.0));
        assert_eq!(p0.background_pos_y_pct, Some(50.0));
        let p1500 = at(1500.0);
        assert!((p1500.background_pos_x_pct.unwrap() - 50.0).abs() < 1e-3);
        assert_eq!(p1500.background_pos_y_pct, Some(50.0));
        let p3000 = at(3000.0);
        assert!((p3000.background_pos_x_pct.unwrap() - 100.0).abs() < 1e-3);
        assert_eq!(p3000.background_pos_y_pct, Some(50.0));
        let p4500 = at(4500.0);
        assert!((p4500.background_pos_x_pct.unwrap() - 50.0).abs() < 1e-3);
        let p6000 = at(6000.0);
        assert_eq!(p6000.background_pos_x_pct, Some(0.0));
        assert_eq!(p6000.background_pos_y_pct, Some(50.0));
        // Unrelated paint fields remain at base values.
        assert_eq!(p0.opacity, 1.0);
        assert_eq!(p0.transform, Transform2D::default());
        assert_eq!(p0.stroke_dashoffset, 0.0);
        assert_eq!(p0.r, None);
    }

    #[test]
    fn gradientshift_linear_vs_ease_in_out_per_segment() {
        let css = "\
            @keyframes gradientshift { \
              0%, 100% { background-position: 0% 50% } \
              50% { background-position: 100% 50% } \
            } \
            .lin { animation: gradientshift 6s linear infinite; } \
            .ease { animation: gradientshift 6s ease-in-out infinite; }";
        let (sheet, st) = sheet_and_styles(css, "<div class='lin'></div><div class='ease'></div>");
        let sheets = std::slice::from_ref(&sheet);
        let x = |i: usize, t: f32| animated_paint_at(&st[i], sheets, t).background_pos_x_pct.unwrap();
        assert!((x(0, 750.0) - 25.0).abs() < 1e-3, "linear 12.5% iteration: {}", x(0, 750.0));
        assert!((x(0, 1500.0) - 50.0).abs() < 1e-3);
        assert!((x(0, 3000.0) - 100.0).abs() < 1e-3);
        let expected_ease = timing_sample(TimingFunction::EaseInOut, 0.25) * 100.0;
        assert!(
            (x(1, 750.0) - expected_ease).abs() < 1e-3,
            "ease-in-out segment ease: {} vs {}",
            x(1, 750.0),
            expected_ease
        );
        assert!((x(1, 1500.0) - 50.0).abs() < 1e-3);
        assert!((x(1, 3000.0) - 100.0).abs() < 1e-3);
        assert!((x(1, 6000.0) - 0.0).abs() < 1e-3);
    }

    #[test]
    fn animated_paint_background_position_none_without_animation_and_mixed() {
        let css = "\
            @keyframes fade { from { opacity: 0 } to { opacity: 1 } } \
            @keyframes gp { from { background-position: 0% 50% } to { background-position: 100% 50% } } \
            .plain { background-position: 20% 80%; } \
            .fade { background-position: 20% 80%; animation: fade 1s linear; } \
            .gp { animation: gp 1s linear; } \
            .both { animation: fade 1s linear, gp 1s linear; } \
            .spin { animation: gp 1s linear, fade 1s linear; }";
        let (sheet, st) = sheet_and_styles(
            css,
            "<div class='plain'></div><div class='fade'></div><div class='gp'></div>\
             <div class='both'></div><div class='spin'></div>",
        );
        let sheets = std::slice::from_ref(&sheet);
        let plain = animated_paint_at(&st[0], sheets, 500.0);
        assert_eq!(plain.background_pos_x_pct, None);
        assert_eq!(plain.background_pos_y_pct, None);

        let fade = animated_paint_at(&st[1], sheets, 500.0);
        assert!((fade.opacity - 0.5).abs() < 1e-4);
        assert_eq!(fade.background_pos_x_pct, None);
        assert_eq!(fade.background_pos_y_pct, None);

        let gp = animated_paint_at(&st[2], sheets, 500.0);
        assert!((gp.background_pos_x_pct.unwrap() - 50.0).abs() < 1e-4);
        assert_eq!(gp.background_pos_y_pct, Some(50.0));

        let both = animated_paint_at(&st[3], sheets, 500.0);
        assert!((both.opacity - 0.5).abs() < 1e-4);
        assert!((both.background_pos_x_pct.unwrap() - 50.0).abs() < 1e-4);
        assert_eq!(both.background_pos_y_pct, Some(50.0));

        let spin = animated_paint_at(&st[4], sheets, 500.0);
        assert!((spin.opacity - 0.5).abs() < 1e-4);
        assert!((spin.background_pos_x_pct.unwrap() - 50.0).abs() < 1e-4);
        assert_eq!(spin.background_pos_y_pct, Some(50.0));
        // animated_style_at remains opacity/transform only.
        let (o, t) = animated_style_at(&st[3], sheets, 500.0);
        assert!((o - 0.5).abs() < 1e-4);
        assert_eq!(t, Transform2D::default());
    }

    #[test]
    fn animated_paint_background_position_delay_fill_and_after_end() {
        let css = "\
            @keyframes gp { from { background-position: 0% 50% } to { background-position: 100% 50% } } \
            .none { animation: gp 1s linear 500ms; } \
            .back { animation: gp 1s linear 500ms backwards; } \
            .forw { animation: gp 1s linear 500ms forwards; } \
            .both { animation: gp 1s linear 500ms both; }";
        let (sheet, st) = sheet_and_styles(
            css,
            "<div class='none'></div><div class='back'></div>\
             <div class='forw'></div><div class='both'></div>",
        );
        let sheets = std::slice::from_ref(&sheet);
        // Before delay (t=250): no fill -> no background-position track override.
        for i in [0usize, 2] {
            let p = animated_paint_at(&st[i], sheets, 250.0);
            assert_eq!(p.background_pos_x_pct, None, "index {i}");
            assert_eq!(p.background_pos_y_pct, None, "index {i}");
        }
        // Backwards/both fill at delay start -> implicit start keyframe.
        for i in [1usize, 3] {
            let p = animated_paint_at(&st[i], sheets, 250.0);
            assert_eq!(p.background_pos_x_pct, Some(0.0), "index {i}");
            assert_eq!(p.background_pos_y_pct, Some(50.0), "index {i}");
        }
        // Active mid-point (t=1000).
        for i in 0..4 {
            let p = animated_paint_at(&st[i], sheets, 1000.0);
            assert!((p.background_pos_x_pct.unwrap() - 50.0).abs() < 1e-4, "index {i}");
            assert_eq!(p.background_pos_y_pct, Some(50.0), "index {i}");
        }
        // After end (t=2000): forwards/both keep end; none/back drop override.
        for i in [0usize, 1] {
            let p = animated_paint_at(&st[i], sheets, 2000.0);
            assert_eq!(p.background_pos_x_pct, None, "index {i}");
            assert_eq!(p.background_pos_y_pct, None, "index {i}");
        }
        for i in [2usize, 3] {
            let p = animated_paint_at(&st[i], sheets, 2000.0);
            assert_eq!(p.background_pos_x_pct, Some(100.0), "index {i}");
            assert_eq!(p.background_pos_y_pct, Some(50.0), "index {i}");
        }
    }

    #[test]
    fn animated_paint_background_position_implicit_endpoints_base_percent() {
        let css = "\
            @keyframes mid { 50% { background-position: 100% 0% } } \
            .pct { background-position: 20% 80%; animation: mid 1s linear infinite; }";
        let (sheet, st) = sheet_and_styles(css, "<div class='pct'></div>");
        let sheets = std::slice::from_ref(&sheet);
        let at = |t: f32| animated_paint_at(&st[0], sheets, t);
        let p0 = at(0.0);
        assert_eq!(p0.background_pos_x_pct, Some(20.0));
        assert_eq!(p0.background_pos_y_pct, Some(80.0));
        let p250 = at(250.0);
        assert!((p250.background_pos_x_pct.unwrap() - 60.0).abs() < 1e-4);
        assert!((p250.background_pos_y_pct.unwrap() - 40.0).abs() < 1e-4);
        let p500 = at(500.0);
        assert_eq!(p500.background_pos_x_pct, Some(100.0));
        assert_eq!(p500.background_pos_y_pct, Some(0.0));
        let p750 = at(750.0);
        assert!((p750.background_pos_x_pct.unwrap() - 60.0).abs() < 1e-4);
        assert!((p750.background_pos_y_pct.unwrap() - 40.0).abs() < 1e-4);
        let p1000 = at(1000.0);
        assert_eq!(p1000.background_pos_x_pct, Some(20.0));
        assert_eq!(p1000.background_pos_y_pct, Some(80.0));
    }

    #[test]
    fn animated_paint_background_position_implicit_endpoint_fallbacks() {
        let css = "\
            @keyframes mid { 50% { background-position: 100% 0% } } \
            .px { background-position: 10px 20px; animation: mid 1s linear infinite; } \
            .mixed { background-position: 10px 30%; animation: mid 1s linear infinite; }";
        let (sheet, st) = sheet_and_styles(css, "<div class='px'></div><div class='mixed'></div>");
        let sheets = std::slice::from_ref(&sheet);
        let px0 = animated_paint_at(&st[0], sheets, 0.0);
        assert_eq!(px0.background_pos_x_pct, Some(0.0));
        assert_eq!(px0.background_pos_y_pct, Some(50.0));
        let px250 = animated_paint_at(&st[0], sheets, 250.0);
        assert!((px250.background_pos_x_pct.unwrap() - 50.0).abs() < 1e-4);
        assert!((px250.background_pos_y_pct.unwrap() - 25.0).abs() < 1e-4);
        let mixed0 = animated_paint_at(&st[1], sheets, 0.0);
        assert_eq!(mixed0.background_pos_x_pct, Some(0.0));
        assert_eq!(mixed0.background_pos_y_pct, Some(30.0));
    }

    #[test]
    fn letter_spacing_parses_length_units_normal_negative_and_invalid() {
        let css = "\
            .a { letter-spacing: 2px; } \
            .b { letter-spacing: .25em; font-size: 20px; } \
            .c { letter-spacing: 1rem; } \
            .d { letter-spacing: 6pt; } \
            .e { letter-spacing: calc(.1em + 1px); font-size: 20px; } \
            .f { letter-spacing: normal; } \
            .g { letter-spacing: -1.5px; } \
            .h { letter-spacing: 10%; } \
            .i { letter-spacing: 2px; letter-spacing: bogus; } \
            .j { letter-spacing: 0; } \
            .k { letter-spacing: .25em; font-size: 20px; } \
            .l { font: 20px/1.5 Arial; letter-spacing: .25em; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div><div class='i'></div>\
             <div class='j'></div><div class='k'></div><div class='l'></div>",
        );
        assert!((st[0].letter_spacing - 2.0).abs() < 1e-4);
        assert!((st[1].letter_spacing - 5.0).abs() < 1e-4, "em of 20px: {}", st[1].letter_spacing);
        assert!((st[2].letter_spacing - 16.0).abs() < 1e-4);
        assert!((st[3].letter_spacing - 8.0).abs() < 1e-4, "6pt = 8px: {}", st[3].letter_spacing);
        assert!((st[4].letter_spacing - 3.0).abs() < 1e-4, "calc .1em+1px: {}", st[4].letter_spacing);
        assert_eq!(st[5].letter_spacing, 0.0);
        assert!((st[6].letter_spacing + 1.5).abs() < 1e-4);
        assert_eq!(st[7].letter_spacing, 0.0, "percent is invalid for letter-spacing");
        assert!((st[8].letter_spacing - 2.0).abs() < 1e-4, "invalid later decl ignored");
        assert_eq!(st[9].letter_spacing, 0.0);
        assert!((st[10].letter_spacing - 5.0).abs() < 1e-4);
        assert!((st[11].letter_spacing - 5.0).abs() < 1e-4, "font shorthand size feeds em: {}", st[11].letter_spacing);
    }

    #[test]
    fn letter_spacing_inherits_and_children_override() {
        let css = "\
            .parent { letter-spacing: 3px; } \
            .child { color: #ff0000; } \
            .override { letter-spacing: 1px; } \
            .normal { letter-spacing: normal; }";
        let st = parent_and_child_styles(
            css,
            "<div class='parent'><span class='child'></span><span class='child override'></span><span class='child normal'></span></div>",
        );
        assert_eq!(st.len(), 4);
        assert_eq!(st[0].letter_spacing, 3.0);
        assert_eq!(st[1].letter_spacing, 3.0, "child inherits parent spacing");
        assert_eq!(st[2].letter_spacing, 1.0, "child override wins");
        assert_eq!(st[3].letter_spacing, 0.0, "normal resets inherited spacing");
        assert_eq!(ComputedStyle::initial().letter_spacing, 0.0);
    }

    #[test]
    fn letter_spacing_wide_keywords_inherit_initial_unset() {
        let css = "\
            .inherit { letter-spacing: inherit; } \
            .initial { letter-spacing: initial; } \
            .unset { letter-spacing: unset; }";
        let st = parent_and_child_styles(
            css,
            "<div style='letter-spacing:4px'>\
               <span class='inherit'></span><span class='initial'></span><span class='unset'></span>\
             </div>",
        );
        assert_eq!(st.len(), 4);
        assert_eq!(st[0].letter_spacing, 4.0);
        assert_eq!(st[1].letter_spacing, 4.0);
        assert_eq!(st[2].letter_spacing, 0.0);
        assert_eq!(st[3].letter_spacing, 4.0);
    }

    #[test]
    fn letter_spacing_var_inline_and_important_cascade() {
        let css = "\
            .a { --ls: 2.5px; letter-spacing: var(--ls); } \
            .b { letter-spacing: 1px; letter-spacing: 3px; } \
            .c { letter-spacing: 2px !important; } \
            .d { letter-spacing: 4px; letter-spacing: var(--missing); } \
            .e { letter-spacing: 2px !important; } \
            .f { letter-spacing: 2px !important; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div>\
             <div class='c' style='letter-spacing:5px'></div>\
             <div class='d'></div>\
             <div class='e' style='letter-spacing:5px'></div>\
             <div class='f' style='letter-spacing:6px !important'></div>\
             <div class='g' style='--ls:7px;letter-spacing:var(--ls)'></div>",
        );
        assert_eq!(st.len(), 7);
        assert!((st[0].letter_spacing - 2.5).abs() < 1e-4, "var(--ls): {}", st[0].letter_spacing);
        assert!((st[1].letter_spacing - 3.0).abs() < 1e-4);
        assert!((st[2].letter_spacing - 2.0).abs() < 1e-4, "author important beats inline normal");
        assert_eq!(st[3].letter_spacing, 0.0, "unresolved var is unset -> inherited body 0");
        assert!((st[4].letter_spacing - 2.0).abs() < 1e-4);
        assert!((st[5].letter_spacing - 6.0).abs() < 1e-4, "inline important wins");
        assert!((st[6].letter_spacing - 7.0).abs() < 1e-4, "inline custom property expands");
    }

    #[test]
    fn letter_spacing_supports_conditions() {
        let css = "\
            @supports (letter-spacing: 2px) { .a { color: #ff0000; } } \
            @supports (letter-spacing: .1em) { .b { color: #ff0000; } } \
            @supports (letter-spacing: normal) { .c { color: #ff0000; } } \
            @supports (letter-spacing: calc(.1em + 1px)) { .d { color: #ff0000; } } \
            @supports (letter-spacing: var(--ls)) { .e { color: #ff0000; } } \
            @supports (letter-spacing: 10%) { .bad1 { color: #ff0000; } } \
            @supports (letter-spacing: bogus) { .bad2 { color: #ff0000; } }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='bad1'></div><div class='bad2'></div>",
        );
        let red = Color::rgb(255, 0, 0);
        for i in 0..5 {
            assert_eq!(st[i].color, red, "supported declaration {i} should apply");
        }
        assert_ne!(st[5].color, red, "percent letter-spacing unsupported");
        assert_ne!(st[6].color, red, "bogus letter-spacing unsupported");
    }


    #[test]
    fn letter_spacing_em_computes_on_element_and_inherits_computed_px() {
        let css = "\
            .parent { font-size: 30px; letter-spacing: .2em; } \
            .child { font-size: 10px; } \
            .own { font-size: 10px; letter-spacing: .2em; }";
        let st = parent_and_child_styles(
            css,
            "<div class='parent'><span class='child'></span><span class='own'></span></div>",
        );
        assert_eq!(st.len(), 3);
        assert!((st[0].letter_spacing - 6.0).abs() < 1e-4, "30px * .2 = 6px");
        assert!(
            (st[1].letter_spacing - 6.0).abs() < 1e-4,
            "inherited computed 6px, not re-resolved at child 10px: {}",
            st[1].letter_spacing
        );
        assert!(
            (st[2].letter_spacing - 2.0).abs() < 1e-4,
            "child's own .2em resolves at 10px: {}",
            st[2].letter_spacing
        );
    }

    #[test]
    fn pointer_events_parses_auto_none_inline_important_and_ignores_invalid() {
        assert_eq!(ComputedStyle::initial().pointer_events, PointerEvents::Auto);
        let css = "\
            .a { pointer-events: none; } \
            .b { pointer-events: auto; } \
            .c { pointer-events: none; } \
            .d { pointer-events: auto !important; } \
            .e { pointer-events: none !important; } \
            .f { pointer-events: none; } \
            .g { pointer-events: none; }";
        let st = styles_for(
            css,
            "<div class='a'></div>\
             <div class='b'></div>\
             <div class='c' style='pointer-events: auto'></div>\
             <div class='d' style='pointer-events: none !important'></div>\
             <div class='e' style='pointer-events: auto'></div>\
             <div class='f' style='pointer-events: bogus'></div>\
             <div class='g' style='pointer-events: auto'></div>",
        );
        assert_eq!(st.len(), 7);
        assert_eq!(st[0].pointer_events, PointerEvents::None);
        assert_eq!(st[1].pointer_events, PointerEvents::Auto);
        assert_eq!(st[2].pointer_events, PointerEvents::Auto, "inline auto beats author normal");
        assert_eq!(st[3].pointer_events, PointerEvents::None, "inline !important beats author !important");
        assert_eq!(st[4].pointer_events, PointerEvents::None, "author !important beats inline normal");
        assert_eq!(st[5].pointer_events, PointerEvents::None, "invalid inline value is ignored");
        assert_eq!(st[6].pointer_events, PointerEvents::Auto, "inline auto wins over author none");
    }

    #[test]
    fn pointer_events_is_inherited_and_css_wide_keywords_work() {
        let css = "\
            .parent { pointer-events: none; } \
            .inh { pointer-events: inherit; } \
            .auto { pointer-events: auto; } \
            .init { pointer-events: initial; } \
            .unset { pointer-events: unset; }";
        let st = parent_and_child_styles(
            css,
            "<div class='parent'>\
               <span class='plain'></span>\
               <span class='inh'></span>\
               <span class='auto'></span>\
               <span class='init'></span>\
               <span class='unset'></span>\
             </div>",
        );
        assert_eq!(st.len(), 6);
        assert_eq!(st[0].pointer_events, PointerEvents::None);
        assert_eq!(st[1].pointer_events, PointerEvents::None, "plain child inherits none");
        assert_eq!(st[2].pointer_events, PointerEvents::None, "inherit copies parent");
        assert_eq!(st[3].pointer_events, PointerEvents::Auto, "explicit auto re-enables child");
        assert_eq!(st[4].pointer_events, PointerEvents::Auto, "initial resets to auto");
        assert_eq!(st[5].pointer_events, PointerEvents::None, "unset inherits inherited property");
    }

    #[test]
    fn pointer_events_var_resolves_and_unresolved_var_behaves_like_unset() {
        let css = "\
            .p { --pe: none; pointer-events: var(--pe); } \
            .u { pointer-events: var(--missing); }";
        let st = parent_and_child_styles(
            css,
            "<div class='p'><span class='u'></span></div>",
        );
        assert_eq!(st.len(), 2);
        assert_eq!(st[0].pointer_events, PointerEvents::None, "var(--pe) resolves to none");
        assert_eq!(
            st[1].pointer_events,
            PointerEvents::None,
            "unresolved var falls back to unset (inherit) on inherited property"
        );
        let inline = styles_for(
            "",
            "<div style='--pe: none; pointer-events: var(--pe)'></div>\
             <div style='--pe: auto; pointer-events: var(--pe)'></div>",
        );
        assert_eq!(inline[0].pointer_events, PointerEvents::None);
        assert_eq!(inline[1].pointer_events, PointerEvents::Auto);
    }

    #[test]
    fn pointer_events_supports_conditions_and_property_list() {
        let css = "\
            @supports (pointer-events: none) { .a { color: #ff0000; } } \
            @supports (pointer-events: auto) { .b { color: #ff0000; } } \
            @supports (pointer-events: inherit) { .c { color: #ff0000; } } \
            @supports (pointer-events: var(--pe)) { .d { color: #ff0000; } } \
            @supports (pointer-events: bogus) { .bad1 { color: #ff0000; } } \
            @supports (pointer-events: 1) { .bad2 { color: #ff0000; } }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='bad1'></div><div class='bad2'></div>",
        );
        let red = Color::rgb(255, 0, 0);
        for i in 0..4 {
            assert_eq!(st[i].color, red, "supported pointer-events condition {i}");
        }
        assert_ne!(st[4].color, red, "bogus pointer-events value unsupported");
        assert_ne!(st[5].color, red, "numeric pointer-events value unsupported");
    }

    #[test]
    fn hover_compound_descendant_and_child_selectors() {
        let doc = html::parse(
            "<html><body>\
             <div id='p1' class='parent' data-foren-hovered=''>\
               <button id='b1' class='btn' data-foren-hovered=''>B</button>\
               <span id='c1' class='child'>C</span>\
             </div>\
             <div id='p2' class='parent'>\
               <button id='b2' class='btn'>B2</button>\
               <span id='c2' class='child'>C2</span>\
             </div>\
             </body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let p1 = find_id(body, "p1");
        let b1 = find_id(body, "b1");
        let c1 = find_id(body, "c1");
        let p2 = find_id(body, "p2");
        let b2 = find_id(body, "b2");
        let c2 = find_id(body, "c2");
        let root_anc = [html_el, body];
        let p1_anc = [html_el, body, p1];
        let p2_anc = [html_el, body, p2];
        let m = |s: &str, el: &crate::html::Element, anc: &[&crate::html::Element]| {
            Selector::parse(s).unwrap_or_else(|| panic!("parse {s}")).matches(el, anc)
        };
        assert!(m(".btn:hover", b1, &p1_anc));
        assert!(!m(".btn:hover", b2, &p2_anc), "unmarked btn must not hover");
        assert!(m(".parent:hover", p1, &root_anc));
        assert!(!m(".parent:hover", p2, &root_anc));
        assert!(m(".parent:hover .child", c1, &p1_anc));
        assert!(!m(".parent:hover .child", c2, &p2_anc));
        assert!(m(".parent:hover > .child", c1, &p1_anc));
        assert!(!m(".parent:hover > .child", c2, &p2_anc));
        assert!(m(".parent:hover .btn", b1, &p1_anc));
        assert!(!m(".parent:hover .btn", b2, &p2_anc));
    }

    #[test]
    fn hover_inside_not_is_and_where_selectors() {
        let doc = html::parse(
            "<html><body>\
             <div id='m' class='marked' data-foren-hovered=''></div>\
             <div id='u' class='plain'></div>\
             <div id='alt' class='alt'></div>\
             </body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let anc = [html_el, body];
        let marked = find_id(body, "m");
        let unmarked = find_id(body, "u");
        let alt = find_id(body, "alt");
        let m = |s: &str, el: &crate::html::Element| {
            Selector::parse(s).unwrap_or_else(|| panic!("parse {s}")).matches(el, &anc)
        };
        assert!(!m(":not(:hover)", marked));
        assert!(m(":not(:hover)", unmarked));
        assert!(m("div:not(:hover)", unmarked));
        assert!(m(":is(:hover, .alt)", marked));
        assert!(!m(":is(:hover, .alt)", unmarked));
        assert!(m(":is(:hover, .alt)", alt));
        assert!(m(":where(:hover)", marked));
        assert!(!m(":where(:hover)", unmarked));
        assert!(m(":not(:is(:hover))", unmarked));
        assert!(!m(":not(:is(:hover))", marked));
        assert_eq!(
            Selector::parse(":where(:hover)").unwrap().specificity(),
            Specificity::default()
        );
    }

    #[test]
    fn hover_specificity_equals_a_class_and_cascades_by_order() {
        assert_eq!(
            Selector::parse(".btn:hover").unwrap().specificity(),
            Selector::parse(".btn.on").unwrap().specificity(),
            "pseudo-class contributes one class like .on"
        );
        assert_eq!(
            Selector::parse("a:hover").unwrap().specificity(),
            Selector::parse("a.on").unwrap().specificity()
        );
        assert_eq!(
            Selector::parse(":hover").unwrap().specificity(),
            Selector::parse(".on").unwrap().specificity()
        );
        assert_eq!(
            Selector::parse(".a[data-x]:hover").unwrap().specificity(),
            Specificity { ids: 0, classes: 3, tags: 0 }
        );

        let css = "\
            .a { color: #ff0000; } .a:hover { color: #0000ff; } \
            .b:hover { color: #0000ff; } .b.on { color: #ff0000; } \
            .c.on { color: #ff0000; } .c:hover { color: #0000ff; }";
        let st = styles_for(
            css,
            "<div class='a' data-foren-hovered=''></div>\
             <div class='b on' data-foren-hovered=''></div>\
             <div class='c on' data-foren-hovered=''></div>",
        );
        assert_eq!(
            st[0].color,
            Color::rgb(0, 0, 255),
            ".a:hover beats .a (one extra class specificity)"
        );
        assert_eq!(
            st[1].color,
            Color::rgb(255, 0, 0),
            "later .b.on wins over equal-specificity .b:hover"
        );
        assert_eq!(
            st[2].color,
            Color::rgb(0, 0, 255),
            "later .c:hover wins over equal-specificity .c.on"
        );
    }

    #[test]
    fn hover_unmarked_does_not_match_and_other_dynamic_pseudos_never_match() {
        let doc = html::parse(
            "<html><body>\
             <a id='hot' class='btn' data-foren-hovered='' href='#'>H</a>\
             <a id='cold' class='btn' href='#'>C</a>\
             </body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let anc = [html_el, body];
        let hot = find_id(body, "hot");
        let cold = find_id(body, "cold");
        let m = |s: &str, el: &crate::html::Element| {
            Selector::parse(s).unwrap_or_else(|| panic!("parse {s}")).matches(el, &anc)
        };
        assert!(m("a:hover", hot));
        assert!(!m("a:hover", cold));
        for other in [
            "a:active",
            "a:focus",
            "a:focus-visible",
            "a:visited",
            "a:target",
            "a:hover:focus",
            "a:hover:active",
            "a:hover:visited",
        ] {
            assert!(!m(other, hot), "{other} must still never match a hovered element");
        }
    }

    #[test]
    fn hover_pseudo_element_rules_match_owner_when_hovered() {
        let doc = html::parse(
            "<html><body>\
             <div id='card' class='card' data-foren-hovered=''><span id='kid'>K</span></div>\
             <div id='plain' class='card'></div>\
             </body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let anc = [html_el, body];
        let card = find_id(body, "card");
        let plain = find_id(body, "plain");
        let sel = Selector::parse(".card:hover::before").unwrap();
        assert_eq!(sel.pseudo, Pseudo::Before);
        assert_eq!(
            sel.specificity(),
            Specificity { ids: 0, classes: 2, tags: 1 }
        );
        assert!(sel.matches_pseudo(card, &anc, Pseudo::Before));
        assert!(!sel.matches_pseudo(card, &anc, Pseudo::After));
        assert!(!sel.matches_pseudo(plain, &anc, Pseudo::Before));

        let sheet = parse_stylesheet(
            ".card:hover::before { content: 'H'; color: #ff0000; }",
        );
        let sheets = std::slice::from_ref(&sheet);
        let owner_style = ComputedStyle::initial();
        let hot = compute_pseudo_style(
            card,
            &owner_style,
            sheets,
            16.0,
            vp(),
            &anc,
            Pseudo::Before,
        )
        .expect("hovered ::before style");
        assert_eq!(hot.content.as_deref(), Some("H"));
        assert_eq!(hot.color, Color::rgb(255, 0, 0));
        assert!(
            compute_pseudo_style(
                plain,
                &owner_style,
                sheets,
                16.0,
                vp(),
                &anc,
                Pseudo::Before,
            )
            .is_none(),
            "unhovered owner must not generate hover ::before content"
        );
    }

    #[test]
    fn cursor_parses_all_keywords_case_insensitive_and_ignores_invalid() {
        assert_eq!(ComputedStyle::initial().cursor, CursorKind::Auto);
        let css = "\
            .a { cursor: auto; } .b { cursor: default; } .c { cursor: pointer; } \
            .d { cursor: text; } .e { cursor: move; } .f { cursor: grab; } \
            .g { cursor: grabbing; } .h { cursor: not-allowed; } .i { cursor: wait; } \
            .j { cursor: help; } .k { cursor: POINTER; } \
            .bad { cursor: bogus; } .prev { cursor: pointer; cursor: bogus; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div><div class='i'></div>\
             <div class='j'></div><div class='k'></div><div class='bad'></div>\
             <div class='prev'></div>",
        );
        let expected = [
            CursorKind::Auto,
            CursorKind::Default,
            CursorKind::Pointer,
            CursorKind::Text,
            CursorKind::Move,
            CursorKind::Grab,
            CursorKind::Grabbing,
            CursorKind::NotAllowed,
            CursorKind::Wait,
            CursorKind::Help,
            CursorKind::Pointer,
            CursorKind::Auto,
            CursorKind::Pointer,
        ];
        for (i, kind) in expected.into_iter().enumerate() {
            assert_eq!(st[i].cursor, kind, "cursor index {i}");
        }
    }

    #[test]
    fn cursor_comma_list_and_url_fallback_pick_first_supported_keyword() {
        let css = "\
            .a { cursor: url(hand.cur), pointer; } \
            .b { cursor: url(hand.cur) 4 4, grab; } \
            .c { cursor: url(data:image/svg+xml,<svg pointer>), wait; } \
            .d { cursor: crosshair, help; } \
            .e { cursor: url(hand.cur); } \
            .f { cursor: url(hand.cur), crosshair; } \
            .g { cursor: url(hand.cur), url(other.cur), not-allowed; } \
            .h { cursor: -webkit-grab; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div>",
        );
        let expected = [
            CursorKind::Pointer,
            CursorKind::Grab,
            CursorKind::Wait,
            CursorKind::Help,
            CursorKind::Auto,
            CursorKind::Auto,
            CursorKind::NotAllowed,
            CursorKind::Auto,
        ];
        for (i, kind) in expected.into_iter().enumerate() {
            assert_eq!(st[i].cursor, kind, "cursor fallback index {i}");
        }
    }

    #[test]
    fn cursor_inherits_and_can_be_overridden() {
        let css = "\
            .parent { cursor: grab; } \
            .override { cursor: text; }";
        let st = parent_and_child_styles(
            css,
            "<div class='parent'>\
               <span class='plain'></span>\
               <span class='override'></span>\
             </div>",
        );
        assert_eq!(st.len(), 3);
        assert_eq!(st[0].cursor, CursorKind::Grab);
        assert_eq!(st[1].cursor, CursorKind::Grab, "child inherits parent cursor");
        assert_eq!(st[2].cursor, CursorKind::Text, "explicit child cursor overrides");
    }

    #[test]
    fn cursor_wide_inline_important_and_var() {
        let css = "\
            .parent { cursor: pointer; } \
            .inh { cursor: inherit; } \
            .init { cursor: initial; } \
            .unset { cursor: unset; } \
            .inline { cursor: pointer; } \
            .imp { cursor: pointer !important; } \
            .wins { cursor: pointer !important; } \
            .var { --c: grab; cursor: var(--c); } \
            .miss { cursor: var(--missing); }";
        let st = parent_and_child_styles(
            css,
            "<div class='parent'>\
               <span class='plain'></span>\
               <span class='inh'></span>\
               <span class='init'></span>\
               <span class='unset'></span>\
               <span class='inline' style='cursor:text'></span>\
               <span class='imp' style='cursor:text'></span>\
               <span class='wins' style='cursor:text !important'></span>\
               <span class='var'></span>\
               <span class='miss'></span>\
             </div>",
        );
        let expected = [
            CursorKind::Pointer,
            CursorKind::Pointer,
            CursorKind::Pointer,
            CursorKind::Auto,
            CursorKind::Pointer,
            CursorKind::Text,
            CursorKind::Pointer,
            CursorKind::Text,
            CursorKind::Grab,
            CursorKind::Pointer,
        ];
        assert_eq!(st.len(), expected.len());
        for (i, kind) in expected.into_iter().enumerate() {
            assert_eq!(st[i].cursor, kind, "cursor cascade index {i}");
        }
    }

    #[test]
    fn cursor_supports_conditions_and_property_list() {
        let css = "\
            @supports (cursor: pointer) { .a { color: #ff0000; } } \
            @supports (cursor: not-allowed) { .b { color: #ff0000; } } \
            @supports (cursor: url(hand.cur), pointer) { .c { color: #ff0000; } } \
            @supports (cursor: inherit) { .d { color: #ff0000; } } \
            @supports (cursor: var(--c)) { .e { color: #ff0000; } } \
            @supports (cursor: bogus) { .bad1 { color: #ff0000; } } \
            @supports (cursor: url(hand.cur)) { .bad2 { color: #ff0000; } }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div>\
             <div class='bad1'></div><div class='bad2'></div>",
        );
        let red = Color::rgb(255, 0, 0);
        for i in 0..5 {
            assert_eq!(st[i].color, red, "supported cursor condition {i}");
        }
        assert_ne!(st[5].color, red, "bogus cursor unsupported");
        assert_ne!(st[6].color, red, "url-only cursor unsupported");
    }

    #[test]
    fn form_control_ua_defaults_are_visible_inline_block() {
        let markup = "<input id='txt'>\
            <input id='hidden' type='hidden'>\
            <input id='chk' type='checkbox'>\
            <input id='rad' type='radio'>\
            <input id='sub' type='submit'>\
            <input id='rst' type='reset'>\
            <input id='btn' type='button'>\
            <button id='button'>Go</button>\
            <textarea id='ta'></textarea>\
            <select id='sel'><option>A</option></select>\
            <option id='opt'>O</option>\
            <optgroup id='og'></optgroup>\
            <datalist id='dl'></datalist>";
        let st = styles_for("", markup);
        assert_eq!(st.len(), 13, "body children: {}", st.len());

        let txt = &st[0];
        assert_eq!(txt.display, Display::InlineBlock);
        assert!(txt.box_sizing_border);
        assert_eq!(txt.color, Color::rgb(0x11, 0x11, 0x11));
        assert_eq!(txt.background, Some(Color::rgb(0xff, 0xff, 0xff)));
        assert_eq!(txt.border_top_width, 1.0);
        assert_eq!(txt.border_top_color, Color::rgb(0x76, 0x76, 0x76));
        assert_eq!(txt.border_radius, Some(Length::Px(2.0)));
        assert_eq!(
            (txt.padding_top, txt.padding_right, txt.padding_bottom, txt.padding_left),
            (1.0, 4.0, 1.0, 4.0)
        );
        assert_eq!(txt.vertical_align, VerticalAlign::Middle);
        assert_eq!(txt.cursor, CursorKind::Text);

        assert_eq!(st[1].display, Display::None, "input[type=hidden] stays hidden");
        for idx in [2_usize, 3] {
            let c = &st[idx];
            assert_eq!(c.display, Display::InlineBlock);
            assert_eq!(c.width, Some(Length::Px(13.0)));
            assert_eq!(c.height, Some(Length::Px(13.0)));
            assert_eq!((c.padding_top, c.padding_left), (0.0, 0.0));
            assert_eq!(c.background, Some(Color::rgb(0xff, 0xff, 0xff)));
            assert_eq!(c.border_top_width, 1.0);
            assert_eq!(c.border_top_color, Color::rgb(0x76, 0x76, 0x76));
            assert_eq!(c.cursor, CursorKind::Default);
        }
        for idx in [4_usize, 5, 6, 7] {
            let b = &st[idx];
            assert_eq!(b.display, Display::InlineBlock, "button-like {idx}");
            assert_eq!(b.color, Color::rgb(0x11, 0x11, 0x11));
            assert_eq!(b.background, Some(Color::rgb(0xef, 0xef, 0xef)));
            assert_eq!(b.border_top_width, 1.0);
            assert_eq!(b.border_top_color, Color::rgb(0x76, 0x76, 0x76));
            assert_eq!(b.border_radius, Some(Length::Px(3.0)));
            assert_eq!(
                (b.padding_top, b.padding_right, b.padding_bottom, b.padding_left),
                (2.0, 10.0, 2.0, 10.0)
            );
            assert_eq!(b.text_align, TextAlign::Center);
            assert_eq!(b.cursor, CursorKind::Pointer);
        }

        let ta = &st[8];
        assert_eq!(ta.display, Display::InlineBlock);
        assert_eq!((ta.padding_top, ta.padding_left), (2.0, 4.0));
        assert!(ta.preserve_whitespace);
        assert_eq!(ta.cursor, CursorKind::Text);
        assert_eq!(ta.border_top_width, 1.0);

        let sel = &st[9];
        assert_eq!(sel.display, Display::InlineBlock);
        assert_eq!((sel.padding_top, sel.padding_left), (1.0, 4.0));
        assert_eq!(sel.cursor, CursorKind::Pointer);
        assert_eq!(sel.background, Some(Color::rgb(0xff, 0xff, 0xff)));

        for idx in [10_usize, 11, 12] {
            assert_eq!(st[idx].display, Display::None, "non-rendered form tag {idx}");
        }
        assert_eq!(default_display("option"), Display::None);
        assert_eq!(default_display("optgroup"), Display::None);
        assert_eq!(default_display("datalist"), Display::None);
        assert_eq!(default_display("input"), Display::InlineBlock);
        assert_eq!(default_display("select"), Display::InlineBlock);
        assert_eq!(default_display("textarea"), Display::InlineBlock);
        assert_eq!(default_display("button"), Display::InlineBlock);
    }

    #[test]
    fn form_control_author_css_overrides_ua_defaults() {
        let css = ".f { display: block; width: 250px; height: 44px; \
                   background: #123456; border: 2px dashed #ff0000; border-radius: 7px; \
                   padding: 5px 6px; color: #abcdef; cursor: pointer; }";
        let st = styles_for(
            css,
            "<input class='f'>\
             <input class='f' type='checkbox'>\
             <button class='f'>x</button>\
             <textarea class='f'></textarea>\
             <select class='f'><option>O</option></select>",
        );
        assert_eq!(st.len(), 5);
        for (i, s) in st.iter().enumerate() {
            assert_eq!(s.display, Display::Block, "author display wins {i}");
            assert_eq!(s.width, Some(Length::Px(250.0)), "author width wins {i}");
            assert_eq!(s.height, Some(Length::Px(44.0)), "author height wins {i}");
            assert_eq!(s.background, Some(Color::rgb(0x12, 0x34, 0x56)));
            assert_eq!(s.border_top_width, 2.0);
            assert_eq!(s.border_top_color, Color::rgb(255, 0, 0));
            assert_eq!(s.border_radius, Some(Length::Px(7.0)));
            assert_eq!(
                (s.padding_top, s.padding_right, s.padding_bottom, s.padding_left),
                (5.0, 6.0, 5.0, 6.0)
            );
            assert_eq!(s.color, Color::rgb(0xab, 0xcd, 0xef));
            assert_eq!(s.cursor, CursorKind::Pointer);
        }
    }
    // ---- Selectors Level 3/4 additions ----

    #[test]
    fn has_relative_selectors_descendant_child_lists_and_nesting() {
        let doc = html::parse(
            "<html><body>\
             <div id='a' class='card'><p class='title'></p><div class='body'><span class='tag'></span></div></div>\
             <div id='b' class='card'></div>\
             <div id='n' class='outer'><div class='mid'><span class='leaf'></span></div></div>\
             </body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let anc = [html_el, body];
        let m = |s: &str, id: &str| {
            Selector::parse(s)
                .unwrap_or_else(|| panic!("parse {s}"))
                .matches(find_id(body, id), &anc)
        };
        assert!(m(".card:has(.tag)", "a"));
        assert!(!m(".card:has(.tag)", "b"));
        assert!(m(".card:has(> .title)", "a"));
        assert!(!m(".card:has(> .tag)", "a"));
        assert!(m(".card:has(> .title + .body)", "a"));
        assert!(!m(".card:has(> .body > .title)", "a"));
        assert!(m(".card:has(> .title, > .tag)", "a"));
        assert!(!m(".card:has(*) ", "b"), "empty element has no descendants");
        assert!(m(".card:has(*)", "a"));
        assert!(m(".card:has(> , .tag)", "a"), "forgiving relative list");
        assert!(!Selector::parse(".card:has()").unwrap().matches(find_id(body, "a"), &anc));

        assert!(m(".outer:has(.mid:has(.leaf))", "n"));
        assert!(!m(".outer:has(.mid:has(.missing))", "n"));
        assert_eq!(
            Selector::parse("div:has(#x, .a)").unwrap().specificity(),
            Specificity { ids: 1, classes: 0, tags: 1 }
        );
        assert_eq!(
            Selector::parse(":has(.x)").unwrap().specificity(),
            Specificity { ids: 0, classes: 1, tags: 0 }
        );
    }

    #[test]
    fn has_sibling_relative_selectors_and_anchor_matching() {
        let doc = html::parse(
            "<html><body>\
             <div id='prev'></div>\
             <div id='anchor' class='card'><span class='child'></span></div>\
             <div id='next' class='next'><b class='deep'></b></div>\
             <div id='later' class='later'></div>\
             </body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let anc = [html_el, body];
        let m = |s: &str, id: &str| {
            Selector::parse(s)
                .unwrap_or_else(|| panic!("parse {s}"))
                .matches(find_id(body, id), &anc)
        };
        assert!(m("#prev:has(+ #anchor)", "prev"));
        assert!(m("#anchor:has(+ .next)", "anchor"));
        assert!(!m("#anchor:has(+ .later)", "anchor"));
        assert!(m("#anchor:has(~ .later)", "anchor"));
        assert!(m("#anchor:has(+ .next .deep)", "anchor"));
        assert!(!m("#later:has(+ *)", "later"));
        assert!(m("#next:has(~ .later)", "next"));
        assert_eq!(
            Selector::parse(":has(+ .next)").unwrap().specificity(),
            Specificity { ids: 0, classes: 1, tags: 0 }
        );
    }

    #[test]
    fn nth_child_of_selector_and_nth_last_child_of() {
        let doc = html::parse(
            "<html><body><ul>\
             <li id='a' class='on'></li><li id='b'></li><li id='c' class='on'></li>\
             <li id='d' class='on'></li><li id='e' class='skip'></li>\
             </ul></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let ul = doc.find("ul").unwrap();
        let anc = [html_el, body, ul];
        let m = |s: &str, id: &str| {
            Selector::parse(s)
                .unwrap_or_else(|| panic!("parse {s}"))
                .matches(find_id(body, id), &anc)
        };
        assert!(m("li:nth-child(1 of .on)", "a"));
        assert!(!m("li:nth-child(2 of .on)", "a"));
        assert!(m("li:nth-child(2 of .on)", "c"));
        assert!(!m("li:nth-child(2 of .on)", "e"));
        assert!(m("li:nth-child(3 of .on)", "d"));
        assert!(m("li:nth-last-child(2 of .on)", "c"));
        assert!(!m("li:nth-last-child(2 of .on)", "d"));
        assert!(m("li:nth-child(2n+1 of .on)", "a"));
        assert!(m("li:nth-child(2n+1 of .on)", "d"));
        assert!(!m("li:nth-child(2n+1 of .on)", "c"));
        assert!(m("li:nth-child(3 of .on, .skip)", "d"));
        assert!(m("li:nth-child(4 of .on, .skip)", "e"));
        assert!(m("li:nth-last-child(1 of .on, .skip)", "e"));
        assert_eq!(
            Selector::parse("li:nth-child(2 of .a, #b)").unwrap().specificity(),
            Specificity { ids: 1, classes: 1, tags: 1 }
        );
        assert_eq!(
            Selector::parse(":nth-last-child(odd of .x)").unwrap().specificity(),
            Specificity { ids: 0, classes: 2, tags: 0 }
        );
        for bad in [
            "li:nth-child(2n of)",
            "li:nth-child(foo of .x)",
            "li:nth-child(2 of .a,)",
            "li:nth-child(2 of)",
        ] {
            assert!(Selector::parse(bad).is_none(), "expected invalid: {bad}");
        }
    }

    #[test]
    fn not_is_where_accept_complex_selector_lists() {
        let doc = html::parse(
            "<html><body>\
             <div class='outer'><p id='lead' class='lead'></p><section id='sec'><p id='inner' class='inner'></p></section></div>\
             <div id='other' class='other'><span></span></div>\
             </body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let outer = body.elements().next().unwrap();
        let lead = find_id(body, "lead");
        let sec = find_id(body, "sec");
        let inner = find_id(body, "inner");
        let other = find_id(body, "other");
        let lead_anc = [html_el, body, outer];
        let inner_anc = [html_el, body, outer, sec];
        let m = |s: &str, el: &Element, anc: &[&Element]| {
            Selector::parse(s).unwrap().matches(el, anc)
        };
        assert!(!m("p:not(.outer > p)", lead, &lead_anc));
        assert!(!m("p:not(.outer > p, .inner)", lead, &lead_anc));
        assert!(m("p:not(.outer > p, .missing)", inner, &inner_anc));
        assert!(!m("p:not(.outer > p, .inner)", inner, &inner_anc));
        assert!(m(":is(.outer > p, .outer .inner)", lead, &lead_anc));
        assert!(m(":is(.outer > p, .outer .inner)", inner, &inner_anc));
        assert!(m(":where(section > p, .lead)", inner, &inner_anc));
        assert_eq!(
            Selector::parse(":where(section > p, .lead)").unwrap().specificity(),
            Specificity::default()
        );
        assert!(!m(":not(:has(.inner))", sec, &inner_anc));
        assert!(m(":is(div >, .lead)", lead, &lead_anc), "forgiving :is skips invalid branch");
        assert_eq!(
            Selector::parse(":is(.x, #b)").unwrap().specificity(),
            Specificity { ids: 1, classes: 0, tags: 0 }
        );
        // Other element outside `.outer`.
        let other_ok = Selector::parse("div:not(.outer):is(.other, #nope)")
            .unwrap()
            .matches(other, &[html_el, body]);
        assert!(other_ok);
    }

    #[test]
    fn attribute_selector_flags_and_edge_cases() {
        let doc = html::parse(
            "<html><body>\
             <div id='a' data-k='FooBar' data-x='Hello World' data-empty='' data-dash='foo-bar'></div>\
             <div id='b' data-k='foobar' data-x='hello world'></div>\
             <div id='c' data-dash='-x'></div>\
             <div id='d' data-dash=''></div>\
             <div id='e' title='x, ) ( ]'></div><div id='f' data-empty></div>\
             </body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let anc = [html_el, body];
        let m = |s: &str, id: &str| {
            Selector::parse(s)
                .unwrap_or_else(|| panic!("parse {s}"))
                .matches(find_id(body, id), &anc)
        };
        assert!(m("[data-k='FooBar' i]", "a"));
        assert!(m("[data-k='FooBar' i]", "b"));
        assert!(m("[data-k='FooBar'I]", "a"), "flag without whitespace");
        assert!(m("[data-k='FooBar' s]", "a"));
        assert!(!m("[data-k='FooBar' s]", "b"));
        assert!(!m("[data-k='FooBar']", "b"));
        assert!(m("[data-x='Hello World' i]", "b"));
        assert!(!m("[data-x='Hello World']", "b"));
        assert!(m("[data-dash|='']", "c"), "empty dash value matches leading hyphen");
        assert!(m("[data-dash|='']", "d"));
        assert!(!m("[data-dash|='']", "a"), "missing attr never matches");
        assert!(!m("[data-x^='']", "d"), "empty prefix never matches");
        assert!(!m("[data-x$='']", "d"));
        assert!(!m("[data-x*='']", "d"));
        assert!(m("[data-dash|='-x']", "c"));
        assert!(!m("[data-dash|='-']", "c"));
        assert!(m("[data-empty='']", "a"));
        assert!(m("[data-empty='']", "f"), "boolean attr represents an empty value");
        assert!(m("div[title=\"x, ) ( ]\"]", "e"));
        assert!(m("[data-k=foobar s]", "b"));
        assert!(Selector::parse("[data-k=]").is_none());
        assert!(Selector::parse("[data-k='x' q]").is_none());
    }

    #[test]
    fn lang_dir_scope_pseudos_and_ancestor_lookup() {
        let doc = html::parse(
            "<html lang='en-US' dir='ltr'><body>\
             <p id='p1' lang='fr'></p>\
             <div id='d1' dir='rtl'><span id='s1'></span><span id='s2' dir='ltr'></span></div>\
             <p id='p2' lang='zh-Hant-TW'></p><p id='p3' lang=''></p>\
             </body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let d1 = find_id(body, "d1");
        let s1 = find_id(body, "s1");
        let s2 = find_id(body, "s2");
        let p1 = find_id(body, "p1");
        let p2 = find_id(body, "p2");
        let p3 = find_id(body, "p3");
        let anc = [html_el, body];
        let m = |s: &str, el: &Element, a: &[&Element]| {
            Selector::parse(s)
                .unwrap_or_else(|| panic!("parse {s}"))
                .matches(el, a)
        };
        assert!(m(":lang(en)", html_el, &[]));
        assert!(m(":lang(en-US)", body, &[html_el]));
        assert!(m(":lang(en)", s1, &[html_el, body, d1]));
        assert!(m(":lang(en, fr)", p1, &anc));
        assert!(!m(":lang(fr-CA)", p1, &anc));
        assert!(m("p:lang(zh-Hant)", p2, &anc));
        assert!(m("p:lang(zh)", p2, &anc));
        assert!(m("p:lang('*-TW')", p2, &anc));
        assert!(!m("p:lang(fr)", p2, &anc));
        assert!(m(":lang(*)", p1, &anc));
        assert!(!m(":lang(en)", p3, &anc), "empty lang resets language");
        assert!(!m(":lang(*)", p3, &anc));

        assert!(m(":dir(ltr)", body, &[html_el]));
        assert!(m(":dir(rtl)", d1, &anc));
        assert!(!m(":dir(ltr)", d1, &anc));
        assert!(m(":dir(rtl)", s1, &[html_el, body, d1]));
        assert!(m(":dir(ltr)", s2, &[html_el, body, d1]));
        assert!(!m(":dir(rtl)", s2, &[html_el, body, d1]));
        assert!(!m("p:dir(bogus)", p1, &anc));

        assert!(m(":scope", html_el, &[]), ":scope matches root");
        assert!(m("html:scope", html_el, &[]));
        assert!(!m(":scope", body, &[html_el]));
        assert_eq!(
            Selector::parse(":lang(en)").unwrap().specificity(),
            Specificity { ids: 0, classes: 1, tags: 0 }
        );
    }

    #[test]
    fn form_state_readonly_placeholder_indeterminate() {
        let doc = html::parse(
            "<html><body><form>\
             <input id='t' placeholder='Name'>\
             <input id='tv' placeholder='Name' value='bob'>\
             <input id='ro' readonly>\
             <input id='dis' disabled>\
             <textarea id='ta' placeholder='Hi'></textarea>\
             <textarea id='tat' placeholder='Hi'>x</textarea>\
             <input id='cb' type='checkbox'>\
             <input id='cb2' type='checkbox' indeterminate>\
             <div id='ce' contenteditable='true'><span id='cec'></span></div>\
             <div id='cef' contenteditable='false'><span id='cefc'></span></div>\
             <div id='plain'></div>\
             <input type='radio' name='g' id='r1'><input type='radio' name='g' id='r2'>\
             <input type='radio' name='h' id='h1' checked><input type='radio' name='h' id='h2'>\
             <progress id='pr'></progress><progress id='prv' value='0.5'></progress>\
             <input id='req' required><input id='opt'>\
             </form></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let anc = [html_el, body];
        let m = |s: &str, id: &str| {
            Selector::parse(s)
                .unwrap_or_else(|| panic!("parse {s}"))
                .matches(find_id(body, id), &anc)
        };
        assert!(m("input:read-write", "t"));
        assert!(!m("input:read-only", "t"));
        assert!(m("input:read-only", "ro"));
        assert!(!m("input:read-write", "ro"));
        assert!(m("input:read-only", "dis"));
        assert!(m("textarea:read-write", "ta"));
        assert!(m("textarea:read-only", "tat") == false);

        assert!(m("input:placeholder-shown", "t"));
        assert!(!m("input:placeholder-shown", "tv"));
        assert!(m("textarea:placeholder-shown", "ta"));
        assert!(!m("textarea:placeholder-shown", "tat"));
        assert!(!m("div:placeholder-shown", "plain"));

        assert!(!m("input:indeterminate", "cb"));
        assert!(m("input:indeterminate", "cb2"));
        assert!(m("input:indeterminate", "r1"));
        assert!(m("input:indeterminate", "r2"));
        assert!(!m("input:indeterminate", "h1"));
        assert!(!m("input:indeterminate", "h2"));
        assert!(m("progress:indeterminate", "pr"));
        assert!(!m("progress:indeterminate", "prv"));

        let ce_anc = [html_el, body, find_id(body, "ce")];
        let cef_anc = [html_el, body, find_id(body, "cef")];
        assert!(Selector::parse("span:read-write").unwrap().matches(find_id(body, "cec"), &ce_anc));
        assert!(Selector::parse("span:read-only").unwrap().matches(find_id(body, "cefc"), &cef_anc));
        assert!(m("div:read-only", "plain"));

        assert!(m("input:enabled", "t"));
        assert!(m("input:disabled", "dis"));
        assert!(m("input:required", "req"));
        assert!(m("input:optional", "opt"));
        // Unsupported/dynamic pseudos still parse and never match.
        for s in ["input:focus", "input:focus-visible", "input:target", "input:-moz-focusring"] {
            let sel = Selector::parse(s).unwrap();
            assert!(!sel.matches(find_id(body, "t"), &anc), "{s}");
        }
    }

    #[test]
    fn pseudo_element_rules_are_ignored_safely_without_swallowing() {
        let css = "\
            div::placeholder { color: #ff0000; } \
            p::marker { color: #ff0000; } \
            p::selection { color: #ff0000; } \
            div::backdrop { color: #ff0000; } \
            div::first-line { color: #ff0000; } \
            .ok::before { content: 'x'; color: #010203; } \
            .after { color: #040506; } \
            div::after { content: 'y'; color: #ff0000; }";
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.rules.len(), 3);
        let st = styles_for(
            css,
            "<div class='ok'></div><div class='after'></div>",
        );
        assert_ne!(st[0].color, Color::rgb(255, 0, 0));
        assert_eq!(st[1].color, Color::rgb(0x04, 0x05, 0x06));
        let ok = Selector::parse(".ok::before").unwrap();
        assert_eq!(ok.pseudo, Pseudo::Before);
        let doc = html::parse("<html><body><div class='ok'>x</div></body></html>");
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let div = doc.find("div").unwrap();
        let anc = [html_el, body];
        assert!(ok.matches_pseudo(div, &anc, Pseudo::Before));
        assert!(!ok.matches(div, &anc));
    }

    #[test]
    fn only_of_type_and_other_structural_pseudos_verified() {
        let doc = html::parse(
            "<html><body>\
             <div id='d1'><p id='p1'></p><span id='s1'></span><p id='p2'></p></div>\
             <div id='d2'><p id='p3'></p></div>\
             <div id='wrap'><div id='oc'></div></div>\
             </body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let d1 = find_id(body, "d1");
        let d2 = find_id(body, "d2");
        let m = |s: &str, el: &Element, anc: &[&Element]| {
            Selector::parse(s)
                .unwrap_or_else(|| panic!("parse {s}"))
                .matches(el, anc)
        };
        let a1 = [html_el, body, d1];
        let a2 = [html_el, body, d2];
        let ab = [html_el, body];
        assert!(!m("p:only-of-type", find_id(body, "p1"), &a1));
        assert!(m("span:only-of-type", find_id(body, "s1"), &a1));
        assert!(m("p:only-of-type", find_id(body, "p3"), &a2));
        assert!(m("p:first-of-type", find_id(body, "p1"), &a1));
        assert!(m("p:last-of-type", find_id(body, "p2"), &a1));
        assert!(m("p:nth-last-of-type(2)", find_id(body, "p1"), &a1));
        assert!(m("p:nth-last-of-type(1)", find_id(body, "p2"), &a1));
        assert!(m("div:only-child", find_id(body, "oc"), &[html_el, body, find_id(body, "wrap")]));
        assert!(!m("div:only-child", d2, &ab));
        let _ = d2;
    }

    // ---- At-rules and cascade layers ----

    #[test]
    fn media_range_syntax_and_boolean_conditions() {
        let css = "\
            @media (width >= 700px) { .a { color: red; } } \
            @media (width < 700px) { .b { color: red; } } \
            @media (400px <= width <= 900px) { .c { color: red; } } \
            @media (900px < width <= 1000px) { .d { color: red; } } \
            @media (width >= 700px) and (orientation: landscape) { .e { color: red; } } \
            @media (width < 500px) or (height <= 600px) { .f { color: red; } } \
            @media not (width < 700px) { .g { color: red; } } \
            @media screen and (400px <= width <= 900px) and (not (height < 400px)) { .h { color: red; } } \
            @media (width >= 1000px) { .no1 { color: red; } } \
            @media (1200px <= width <= 1400px) { .no2 { color: red; } } \
            @media (height > 800px) { .no3 { color: red; } } \
            @media (width=800px) { .eq { color: red; } } \
            @media ((width >= 700px) and (height <= 600px)) or (width < 100px) { .group { color: red; } } \
            @media (min-width: 700px) { @media (width >= 750px) { .nest { color: red; } } } \
            @media not (orientation: portrait) { .land { color: red; } }";
        let sheet = parse_stylesheet_with_viewport(css, Viewport { width: 800.0, height: 600.0 });
        let classes: Vec<&str> = sheet
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes[0].as_str())
            .collect();
        assert_eq!(
            classes,
            vec!["a", "c", "e", "f", "g", "h", "eq", "group", "nest", "land"]
        );
        // Range comparisons evaluate against a different viewport.
        let narrow = parse_stylesheet_with_viewport(
            "@media (width >= 700px) { .big { color: red; } } @media (width < 700px) { .small { color: red; } } @media (400px <= width <= 900px) { .mid { color: red; } }",
            Viewport { width: 450.0, height: 800.0 },
        );
        let nc: Vec<&str> = narrow
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes[0].as_str())
            .collect();
        assert_eq!(nc, vec!["small", "mid"]);
    }

    #[test]
    fn cascade_layers_normal_order_and_important_reversal() {
        let css = "\
            @layer reset, base, theme; \
            @layer theme { .t { color: #111111; } .i { color: #222222 !important; } } \
            @layer base { .t { color: #333333; } .i { color: #444444 !important; } } \
            @layer reset { .t { color: #555555; } .i { color: #666666 !important; } } \
            .t { color: #777777; } \
            .i { color: #888888 !important; }";
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.layers, vec!["reset", "base", "theme"]);
        let spans: Vec<_> = sheet
            .rules
            .iter()
            .map(|r| (r.selector.parts[0].classes[0].as_str(), r.layer))
            .collect();
        assert!(spans.contains(&("t", Some(2))));
        assert!(spans.contains(&("t", None)));
        let st = styles_for(css, "<div class='t'></div><div class='i'></div>");
        assert_eq!(st[0].color, Color::rgb(0x77, 0x77, 0x77), "unlayered normal wins");
        assert_eq!(
            st[1].color,
            Color::rgb(0x66, 0x66, 0x66),
            "earlier layer wins !important"
        );
    }

    #[test]
    fn cascade_layers_named_statement_order_and_source_order() {
        let css = "\
            @layer b, a; \
            @layer a { .y { color: #111111; } .z { color: #111111 !important; } } \
            @layer b { .y { color: #222222; } .z { color: #222222 !important; } }";
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.layers, vec!["b", "a"]);
        let st = styles_for(css, "<div class='y'></div><div class='z'></div>");
        assert_eq!(st[0].color, Color::rgb(0x11, 0x11, 0x11), "later layer a wins normal");
        assert_eq!(st[1].color, Color::rgb(0x22, 0x22, 0x22), "earlier layer b wins important");
    }

    #[test]
    fn cascade_layers_anonymous_and_nested_sublayers() {
        let css = "\
            @layer { .a { color: #111111; } } \
            @layer { .a { color: #222222; } } \
            @layer outer { \
              @layer inner { .n { color: #333333; } .q { color: #090909; } } \
              .n { color: #444444; } \
              .m { color: #555555; } \
            } \
            @layer outer { @layer inner { .q { color: #080808; } } } \
            @layer outer { @layer inner2 { .k { color: #666666; } } } \
            @layer outer { .p { color: #777777; } } \
            @layer outer2 { .v { color: #010101; } @layer sub { .v { color: #020202; } } }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='n'></div><div class='m'></div>\
             <div class='q'></div><div class='k'></div><div class='p'></div><div class='v'></div>",
        );
        assert_eq!(st[0].color, Color::rgb(0x22, 0x22, 0x22), "second anonymous layer wins normal");
        assert_eq!(st[1].color, Color::rgb(0x44, 0x44, 0x44), "direct outer layer beats sublayer");
        assert_eq!(st[2].color, Color::rgb(0x55, 0x55, 0x55));
        assert_eq!(st[3].color, Color::rgb(0x08, 0x08, 0x08), "same sublayer later source wins");
        assert_eq!(st[4].color, Color::rgb(0x66, 0x66, 0x66));
        assert_eq!(st[5].color, Color::rgb(0x77, 0x77, 0x77));
        assert_eq!(st[6].color, Color::rgb(0x01, 0x01, 0x01), "outer2 direct beats outer2.sub");
    }

    #[test]
    fn cascade_layers_with_inline_and_specificity() {
        let css = "\
            @layer base { .a { color: #ff0000; } .b { color: #ff0000 !important; } .d { color: #ff0000; } } \
            .a { color: #00ff00; } \
            .b { color: #00ff00 !important; } \
            .d { color: #00ff00 !important; }";
        let st = styles_for(
            css,
            "<div class='a' style='color:#0000ff'></div>\
             <div class='b' style='color:#0000ff'></div>\
             <div class='d'></div>",
        );
        assert_eq!(st[0].color, Color::rgb(0, 0, 255), "inline normal beats author normal");
        assert_eq!(
            st[1].color,
            Color::rgb(255, 0, 0),
            "layered important beats unlayered/inline normal"
        );
        assert_eq!(st[2].color, Color::rgb(0, 255, 0), "unlayered important beats layered normal");
    }

    #[test]
    fn cascade_respects_document_order_across_unequal_sheets() {
        let doc = html::parse(
            "<style>aside { width: 1px } p { color: red } p::before { content: 'a'; color: red }</style>\
             <style>p { color: blue } p::before { color: blue }</style><p>text</p>",
        );
        let sheets = collect_stylesheets(&doc);
        let p = doc.find("p").unwrap();
        let style = compute_style(p, &ComputedStyle::initial(), &sheets, 16.0, vp(), &[]);
        assert_eq!(style.color, Color::rgb(0, 0, 255));
        let before = compute_pseudo_style(p, &style, &sheets, 16.0, vp(), &[], Pseudo::Before).unwrap();
        assert_eq!(before.color, Color::rgb(0, 0, 255));
        assert_eq!(before.content.as_deref(), Some("a"));
    }

    #[test]
    fn linked_css_rebases_url_tokens_without_changing_literals() {
        let base = crate::url::Url::parse("https://cdn.test/css/theme.css").unwrap();
        let css = r#"/* url(fake.png) */
            .a { --image: URL('icons/f(1).png'); background: url(../x.svg#part), url(/y.jpg) }
            .b { content: "url(literal.png)"; filter: url(#mask); src: url(//other.test/z) }
            .c { background: url("data:image/svg+xml,<svg></svg>"); color: var(--url(test)) }"#;
        let expected = r#"/* url(fake.png) */
            .a { --image: url("https://cdn.test/css/icons/f(1).png"); background: url("https://cdn.test/x.svg#part"), url("https://cdn.test/y.jpg") }
            .b { content: "url(literal.png)"; filter: url(#mask); src: url("https://other.test/z") }
            .c { background: url("data:image/svg+xml,<svg></svg>"); color: var(--url(test)) }"#;
        assert_eq!(resolve_stylesheet_urls(css, &base), expected);
    }

    #[test]
    fn linked_css_keeps_quoted_font_paths_and_skips_unsupported_fonts() {
        let base = crate::url::Url::parse("https://cdn.test/css/theme.css").unwrap();
        let css = r#"@font-face { font-family: Demo;
            src: local('url(fake.ttf)'), url(x.woff2?v=1), url('fonts/demo(1).ttf');
        }"#;
        let sheet = parse_stylesheet(&resolve_stylesheet_urls(css, &base));
        assert_eq!(sheet.font_faces[0].url, "https://cdn.test/css/fonts/demo(1).ttf");
    }

    #[test]
    fn document_styles_follow_dom_changes_and_internal_media_queries() {
        let mut styles = DocumentStyles::new([(
            "theme.css".into(),
            "p { color: red } @media (max-width: 600px) { p { color: green } }".into(),
        )]);
        let link = "<link rel='stylesheet' href='theme.css'>";
        let blue = "<style>p { color: blue }</style>";
        let mut color = |head: &str, width| {
            let doc = html::parse(&format!("<head>{head}</head><body><p>text</p></body>"));
            let vp = Viewport { width, ..vp() };
            let sheets = styles.for_viewport(&doc, vp);
            let p = doc.find("p").unwrap();
            compute_style(p, &ComputedStyle::initial(), sheets, 16.0, vp, &[]).color
        };
        assert_eq!(color(&format!("{link}{blue}"), 800.0), Color::rgb(0, 0, 255));
        assert_eq!(color(&format!("{blue}{link}"), 800.0), Color::rgb(255, 0, 0));
        assert_eq!(color(&format!("{blue}{link}"), 600.0), Color::rgb(0, 128, 0));
        assert_eq!(color(blue, 600.0), Color::rgb(0, 0, 255));
        assert_eq!(color("<style>p { color: red }</style>", 600.0), Color::rgb(255, 0, 0));
    }

    #[test]
    fn hover_dependency_follows_nested_selectors_and_stylesheet_removal() {
        let mut styles = DocumentStyles::default();
        for (rule, expected) in [
            ("p { color: red }", false),
            ("a:not(:is(:hover)) { color: blue }", true),
            ("section:has(a:hover) { color: blue }", true),
            ("", false),
        ] {
            let doc = html::parse(&format!("<style>{rule}</style><p>text</p>"));
            styles.for_viewport(&doc, vp());
            assert_eq!(styles.uses_hover(), expected, "{rule}");
        }
    }

    #[test]
    fn style_media_follows_the_current_viewport() {
        let doc = html::parse(
            "<style media=''>p { color: blue }</style>\
             <style media='screen and (max-width: 600px)'>p { color: green }</style>\
             <style media='print'>p { color: red }</style><p>text</p>",
        );
        let color = |width| {
            let viewport = Viewport { width, ..vp() };
            let sheets = collect_stylesheets_with_viewport(&doc, viewport);
            let p = doc.find("p").unwrap();
            compute_style(p, &ComputedStyle::initial(), &sheets, 16.0, viewport, &[]).color
        };
        assert_eq!(color(601.0), Color::rgb(0, 0, 255));
        assert_eq!(color(600.0), Color::rgb(0, 128, 0));
    }

    #[test]
    fn layers_merge_across_stylesheets_in_document_order() {
        let doc = html::parse(
            "<html><head>\
             <style>.a { color: #111111; } @layer x { .l { color: #222222; } .c { color: #111111 !important; } }</style>\
             <style>.a { color: #333333; } @layer x { .l { color: #444444; } .c { color: #222222 !important; } }</style>\
             </head><body><div class='a'></div><div class='l'></div><div class='c'></div></body></html>",
        );
        let sheets = collect_stylesheets(&doc);
        assert_eq!(sheets.len(), 2);
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let hs = compute_style(html_el, &ComputedStyle::initial(), &sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, &sheets, 16.0, vp(), &[html_el]);
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let a = compute_style(divs[0], &bs, &sheets, 16.0, vp(), &anc);
        let l = compute_style(divs[1], &bs, &sheets, 16.0, vp(), &anc);
        let c = compute_style(divs[2], &bs, &sheets, 16.0, vp(), &anc);
        assert_eq!(a.color, Color::rgb(0x33, 0x33, 0x33), "later sheet same specificity wins");
        assert_eq!(l.color, Color::rgb(0x44, 0x44, 0x44), "same named layer merges");
        assert_eq!(c.color, Color::rgb(0x22, 0x22, 0x22), "same layer important later source wins");
    }

    #[test]
    fn supports_selector_and_new_property_value_parsers() {
        let css = "\
            @supports selector(:has(> img)) { .a { color: red; } } \
            @supports selector(a:not(.x)) { .b { color: red; } } \
            @supports selector(div >) { .bad1 { color: red; } } \
            @supports (selector(:is(a, b)) or (display: bogus)) { .c { color: red; } } \
            @supports (object-fit: cover) { .d { color: red; } } \
            @supports (object-fit: bogus) { .bad2 { color: red; } } \
            @supports (transform-origin: left top) { .e { color: red; } } \
            @supports (transform-origin: bogus) { .bad3 { color: red; } } \
            @supports (transition: opacity 200ms ease-in 50ms) { .f { color: red; } } \
            @supports (transition-duration: -1s) { .bad4 { color: red; } } \
            @supports (font: italic small-caps 700 16px/1.5 'Open Sans', sans-serif) { .g { color: red; } } \
            @supports (font: bogus) { .bad5 { color: red; } } \
            @supports (margin: 1px 2px 3px 4px) { .h { color: red; } } \
            @supports (margin: 1px 2px 3px 4px 5px) { .bad6 { color: red; } } \
            @supports (margin-inline: 1rem auto) { .i { color: red; } } \
            @supports (padding: 1px auto) { .bad7 { color: red; } } \
            @supports (aspect-ratio: 16 / 9) { .j { color: red; } } \
            @supports (aspect-ratio: 4/0) { .bad8 { color: red; } } \
            @supports (filter: blur(2px) contrast(1.2) hue-rotate(90deg)) { .k { color: red; } } \
            @supports (filter: unknown(2px)) { .bad9 { color: red; } } \
            @supports (filter: blur(bogus)) { .bad10 { color: red; } } \
            @supports (place-content: space-between center) { .l { color: red; } } \
            @supports (place-content: bogus) { .bad11 { color: red; } } \
            @supports (overflow-wrap: anywhere) { .m { color: red; } } \
            @supports (word-break: bogus) { .bad12 { color: red; } } \
            @supports (font-variant: small-caps) { .n { color: red; } } \
            @supports (font-variant: bogus) { .bad13 { color: red; } } \
            @supports (content: 'x') { .o { color: red; } } \
            @supports (content: bogus) { .bad14 { color: red; } } \
            @supports (line-height: 1.5) { .p { color: red; } } \
            @supports (line-height: bogus) { .bad15 { color: red; } } \
            @supports (text-wrap: balance) { .q { color: red; } } \
            @supports (text-wrap: bogus) { .bad16 { color: red; } } \
            @supports (all: initial) { .r { color: red; } } \
            @supports (all: bogus) { .bad17 { color: red; } } \
            @supports not (object-fit: bogus) { .s { color: red; } } \
            @supports ((object-fit: bogus) or (object-fit: contain)) { .t { color: red; } }";
        let sheet = parse_stylesheet(css);
        let classes: Vec<String> = sheet
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes.join("."))
            .collect();
        assert_eq!(
            classes,
            vec!["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t"]
        );
    }

    // ---- Properties and values ----

    #[test]
    fn logical_margin_padding_and_inset_properties_map_ltr() {
        let css = "\
            .a { margin-inline-start: 10px; margin-inline-end: 20px; margin-block-start: 30px; margin-block-end: 40px; \
                 padding-inline-start: 1px; padding-inline-end: 2px; padding-block-start: 3px; padding-block-end: 4px; \
                 inset-inline-start: 5px; inset-inline-end: 6px; inset-block-start: 7px; inset-block-end: 8px; } \
            .b { margin-inline: 10px 20px; margin-block: 30px; padding-inline: 1px 2px; padding-block: 3px 4px; \
                 inset-inline: 5px 6px; inset-block: 7px 8px; } \
            .c { inset: 1px 2px 3px 4px; } \
            .d { inset: 0 auto; } \
            .e { margin-inline: auto 12px; margin-block-end: auto; } \
            .f { inset: auto; } \
            .g { padding-inline: 5px; padding-block: 6px 7px; } \
            .h { margin-inline-start: 10px; margin-inline-start: initial; margin-inline-end: auto; margin-inline-end: unset; } \
            .i { padding-block-end: 4px; padding-block-end: initial; inset-inline-start: 5px; inset-inline-start: initial; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div><div class='i'></div>",
        );
        let a = &st[0];
        assert_eq!((a.margin_top, a.margin_right, a.margin_bottom, a.margin_left), (30.0, 20.0, 40.0, 10.0));
        assert_eq!((a.padding_top, a.padding_right, a.padding_bottom, a.padding_left), (3.0, 2.0, 4.0, 1.0));
        assert_eq!((a.top.clone(), a.right.clone(), a.bottom.clone(), a.left.clone()), (Some(Length::Px(7.0)), Some(Length::Px(6.0)), Some(Length::Px(8.0)), Some(Length::Px(5.0))));

        let b = &st[1];
        assert_eq!((b.margin_top, b.margin_right, b.margin_bottom, b.margin_left), (30.0, 20.0, 30.0, 10.0));
        assert_eq!((b.padding_top, b.padding_right, b.padding_bottom, b.padding_left), (3.0, 2.0, 4.0, 1.0));
        assert_eq!((b.top.clone(), b.right.clone(), b.bottom.clone(), b.left.clone()), (Some(Length::Px(7.0)), Some(Length::Px(6.0)), Some(Length::Px(8.0)), Some(Length::Px(5.0))));

        let c = &st[2];
        assert_eq!((c.top.clone(), c.right.clone(), c.bottom.clone(), c.left.clone()), (Some(Length::Px(1.0)), Some(Length::Px(2.0)), Some(Length::Px(3.0)), Some(Length::Px(4.0))));
        let d = &st[3];
        assert_eq!((d.top.clone(), d.right.clone(), d.bottom.clone(), d.left.clone()), (Some(Length::Px(0.0)), None, Some(Length::Px(0.0)), None));
        let e = &st[4];
        assert_eq!((e.margin_left, e.margin_left_auto, e.margin_right, e.margin_right_auto), (0.0, true, 12.0, false));
        assert_eq!(e.margin_bottom, 0.0);
        let f = &st[5];
        assert!(f.top.is_none() && f.right.is_none() && f.bottom.is_none() && f.left.is_none());
        let g = &st[6];
        assert_eq!((g.padding_left, g.padding_right, g.padding_top, g.padding_bottom), (5.0, 5.0, 6.0, 7.0));
        let h = &st[7];
        assert_eq!((h.margin_left, h.margin_left_auto, h.margin_right, h.margin_right_auto), (0.0, false, 0.0, false));
        let i = &st[8];
        assert_eq!(i.padding_bottom, 0.0);
        assert!(i.left.is_none());
    }

    #[test]
    fn place_shorthands_and_alignment_longhands() {
        let css = "\
            .a { place-items: center start; } \
            .b { place-content: space-between center; } \
            .c { place-self: end center; } \
            .d { place-items: stretch; } \
            .e { place-content: center; } \
            .f { align-content: space-evenly; justify-items: end; justify-self: center; } \
            .g { place-items: start; } \
            .h { place-items: bogus; } \
            .i { place-content: center start; place-content: bogus; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div><div class='i'></div>",
        );
        assert_eq!(st[0].align_items, AlignItems::Center);
        assert_eq!(st[0].justify_items, Some(JustifyContent::Start));
        assert_eq!(st[1].align_content, Some(JustifyContent::SpaceBetween));
        assert_eq!(st[1].justify_content, JustifyContent::Center);
        assert_eq!(st[2].align_self, Some(AlignItems::End));
        assert_eq!(st[2].justify_self, Some(JustifyContent::Center));
        assert_eq!(st[3].align_items, AlignItems::Stretch);
        assert_eq!(st[4].align_content, Some(JustifyContent::Center));
        assert_eq!(st[4].justify_content, JustifyContent::Center);
        assert_eq!(st[5].align_content, Some(JustifyContent::SpaceEvenly));
        assert_eq!(st[5].justify_items, Some(JustifyContent::End));
        assert_eq!(st[5].justify_self, Some(JustifyContent::Center));
        assert_eq!(st[6].align_items, AlignItems::Start);
        assert_eq!(st[6].justify_items, Some(JustifyContent::Start));
        assert_eq!(st[7].align_items, AlignItems::Stretch);
        assert_eq!(st[7].justify_items, None);
        assert_eq!(st[8].align_content, Some(JustifyContent::Center));
        assert_eq!(st[8].justify_content, JustifyContent::Start);
    }

    #[test]
    fn object_fit_position_and_transform_origin_fields() {
        let css = "\
            .a { object-fit: cover; object-position: center top; } \
            .b { object-fit: scale-down; object-position: 20% 80%; } \
            .c { object-fit: contain; object-fit: bogus; object-position: bogus; } \
            .d { transform-origin: 25% 75%; } \
            .e { transform-origin: 10px 20px; } \
            .f { transform-origin: center; } \
            .g { transform-origin: left top 5px; } \
            .h { transform-origin: bogus; } \
            .i { object-position: 10% 20%; object-position: right bottom; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div><div class='i'></div>",
        );
        assert_eq!(st[0].object_fit, ObjectFit::Cover);
        assert_eq!(st[0].object_position, (Length::Percent(50.0), Length::Px(0.0)));
        assert_eq!(st[1].object_fit, ObjectFit::ScaleDown);
        assert_eq!(st[1].object_position, (Length::Percent(20.0), Length::Percent(80.0)));
        assert_eq!(st[2].object_fit, ObjectFit::Contain);
        assert_eq!(st[2].object_position, (Length::Percent(50.0), Length::Percent(50.0)));
        assert_eq!(st[3].transform_origin, (Length::Percent(25.0), Length::Percent(75.0)));
        assert_eq!(st[4].transform_origin, (Length::Px(10.0), Length::Px(20.0)));
        assert_eq!(st[5].transform_origin, (Length::Percent(50.0), Length::Percent(50.0)));
        assert_eq!(st[6].transform_origin, (Length::Px(0.0), Length::Px(0.0)));
        assert_eq!(st[7].transform_origin, (Length::Percent(50.0), Length::Percent(50.0)));
        assert_eq!(st[8].object_position, (Length::Percent(100.0), Length::Percent(100.0)));
        let init = ComputedStyle::initial();
        assert_eq!(init.object_fit, ObjectFit::Fill);
        assert_eq!(init.object_position, (Length::Percent(50.0), Length::Percent(50.0)));
        assert_eq!(init.transform_origin, (Length::Percent(50.0), Length::Percent(50.0)));
    }

    #[test]
    fn transitions_shorthand_longhands_cycling_and_wide_keywords() {
        let css = "\
            .a { transition: opacity 200ms ease-in 50ms, transform .3s linear; } \
            .b { transition-property: opacity, transform; transition-duration: 1s, 2s; \
                 transition-timing-function: ease-in, cubic-bezier(.1,.2,.3,.4); transition-delay: 10ms; } \
            .c { transition: opacity 2s; transition: none; } \
            .d { transition: opacity .2s; transition-property: initial; } \
            .e { transition: opacity .2s, transform .3s; transition-duration: 1s; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div>",
        );
        let a = &st[0];
        assert_eq!(a.transition_properties, vec!["opacity", "transform"]);
        assert_eq!(a.transitions.len(), 2);
        assert_eq!(a.transitions[0].property, "opacity");
        assert_eq!(a.transitions[0].duration_ms, 200.0);
        assert_eq!(a.transitions[0].delay_ms, 50.0);
        assert_eq!(a.transitions[0].timing, TimingFunction::EaseIn);
        assert_eq!(a.transitions[1].property, "transform");
        assert_eq!(a.transitions[1].duration_ms, 300.0);
        assert_eq!(a.transitions[1].timing, TimingFunction::Linear);

        let b = &st[1];
        assert_eq!(b.transition_properties, vec!["opacity", "transform"]);
        assert_eq!(b.transition_durations, vec![1000.0, 2000.0]);
        assert_eq!(b.transition_delays, vec![10.0]);
        assert_eq!(b.transitions.len(), 2);
        assert_eq!(b.transitions[0].duration_ms, 1000.0);
        assert_eq!(b.transitions[1].duration_ms, 2000.0);
        assert_eq!(b.transitions[0].delay_ms, 10.0);
        assert_eq!(b.transitions[1].delay_ms, 10.0);
        assert_eq!(b.transitions[0].timing, TimingFunction::EaseIn);
        assert_eq!(b.transitions[1].timing, TimingFunction::CubicBezier(0.1, 0.2, 0.3, 0.4));

        let c = &st[2];
        assert!(c.transitions.is_empty());
        assert_eq!(c.transition_properties, vec!["none"]);

        let d = &st[3];
        assert_eq!(d.transition_properties, vec!["all"]);
        assert_eq!(d.transitions.len(), 1);
        assert_eq!(d.transitions[0].property, "all");
        assert_eq!(d.transitions[0].duration_ms, 200.0);

        let e = &st[4];
        assert_eq!(e.transitions.len(), 2);
        assert_eq!(e.transitions[0].duration_ms, 1000.0);
        assert_eq!(e.transitions[1].duration_ms, 1000.0);

        let parent_child = parent_and_child_styles(
            ".p { transition: opacity .5s linear .1s; } .p .child { transition: inherit; } .p .child2 { transition: initial; }",
            "<div class='p'><span class='child'></span><span class='child2'></span></div>",
        );
        assert_eq!(parent_child[0].transitions.len(), 1);
        assert_eq!(parent_child[1].transitions, parent_child[0].transitions);
        assert!(parent_child[2].transitions.is_empty());
        assert_eq!(parent_child[2].transition_properties, vec!["all"]);
    }

    #[test]
    fn filter_parses_all_functions_and_keeps_drop_shadow_mirror() {
        let css = "\
            .a { filter: blur(2px) brightness(1.5) contrast(120%) grayscale(.5) hue-rotate(90deg) \
                 invert(1) opacity(50%) saturate(2) sepia(0.2) drop-shadow(1px 2px 3px red); } \
            .b { filter: none; } \
            .c { filter: url(#f) blur(1px); } \
            .d { filter: blur(2px); filter: blur(-1px); } \
            .e { filter: hue-rotate(0.25turn); } \
            .f { filter: drop-shadow(1px 2px red); filter: contrast(1.2) brightness(2); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>",
        );
        let a = &st[0];
        assert_eq!(a.filter_functions.len(), 10);
        assert_eq!(a.filter_functions[0], FilterFunction::Blur(2.0));
        assert_eq!(a.filter_functions[1], FilterFunction::Brightness(1.5));
        assert!((match a.filter_functions[2] { FilterFunction::Contrast(v) => v, _ => 0.0 } - 1.2).abs() < 1e-4);
        assert_eq!(a.filter_functions[3], FilterFunction::Grayscale(0.5));
        assert_eq!(a.filter_functions[4], FilterFunction::HueRotate(90.0));
        assert_eq!(a.filter_functions[5], FilterFunction::Invert(1.0));
        assert!((match a.filter_functions[6] { FilterFunction::Opacity(v) => v, _ => 0.0 } - 0.5).abs() < 1e-4);
        assert_eq!(a.filter_functions[7], FilterFunction::Saturate(2.0));
        assert_eq!(a.filter_functions[8], FilterFunction::Sepia(0.2));
        match a.filter_functions[9] {
            FilterFunction::DropShadow(s) => {
                assert_eq!((s.offset_x, s.offset_y, s.blur), (1.0, 2.0, 3.0));
                assert_eq!(s.color, Color::rgb(255, 0, 0));
            }
            _ => panic!("expected drop-shadow"),
        }
        assert_eq!(a.drop_shadow.unwrap().blur, 3.0);
        assert!(st[1].filter_functions.is_empty());
        assert!(st[1].drop_shadow.is_none());
        assert_eq!(st[2].filter_functions.len(), 2);
        assert_eq!(st[2].filter_functions[0], FilterFunction::Url("#f".to_string()));
        assert_eq!(st[2].filter_functions[1], FilterFunction::Blur(1.0));
        assert_eq!(st[3].filter_functions, vec![FilterFunction::Blur(2.0)]);
        assert_eq!(st[4].filter_functions, vec![FilterFunction::HueRotate(90.0)]);
        assert_eq!(st[5].filter_functions.len(), 2);
        assert!(st[5].drop_shadow.is_none());
    }

    #[test]
    fn modern_colors_hwb_lab_lch_oklab_oklch_and_color_srgb() {
        let close = |c: Option<Color>, r: u8, g: u8, b: u8, tol: i32| {
            let c = c.unwrap_or_else(|| panic!("expected color near ({r},{g},{b})"));
            let ok = (c.r as i32 - r as i32).abs() <= tol
                && (c.g as i32 - g as i32).abs() <= tol
                && (c.b as i32 - b as i32).abs() <= tol;
            assert!(ok, "got {:?}, expected near ({r},{g},{b}) tol {tol}", c);
            c
        };
        assert_eq!(parse_color("hwb(0 0% 0%)"), Some(Color::rgb(255, 0, 0)));
        assert_eq!(parse_color("hwb(120 0% 0%)"), Some(Color::rgb(0, 255, 0)));
        assert_eq!(parse_color("hwb(0 100% 0%)"), Some(Color::rgb(255, 255, 255)));
        assert_eq!(parse_color("hwb(0 0% 100%)"), Some(Color::rgb(0, 0, 0)));
        assert_eq!(parse_color("hwb(0 50% 50%)"), Some(Color::rgb(128, 128, 128)));
        assert_eq!(parse_color("hwb(0 0% 0% / 50%)"), Some(Color::rgba(255, 0, 0, 128)));

        close(parse_color("lab(100% 0 0)"), 255, 255, 255, 2);
        close(parse_color("lab(0 0 0)"), 0, 0, 0, 2);
        close(parse_color("lab(53.24 80.09 67.2)"), 255, 0, 0, 8);
        close(parse_color("lch(53.24 104.55 40deg)"), 255, 0, 0, 8);
        close(parse_color("oklab(0.62796 0.22486 0.12585)"), 255, 0, 0, 8);
        close(parse_color("oklch(0.62796 0.25768 29.23)"), 255, 0, 0, 8);
        close(parse_color("oklab(1 0 0)"), 255, 255, 255, 2);
        close(parse_color("oklab(0 0 0)"), 0, 0, 0, 2);
        let blue = close(parse_color("oklch(0.452 0.313 264.05)"), 0, 0, 255, 20);
        assert!(blue.b > blue.r && blue.b > blue.g);

        assert_eq!(parse_color("color(srgb 1 0 0)"), Some(Color::rgb(255, 0, 0)));
        assert_eq!(parse_color("color(srgb 0% 50% 100%)"), Some(Color::rgb(0, 128, 255)));
        assert_eq!(parse_color("color(srgb 1 0 0 / 50%)"), Some(Color::rgba(255, 0, 0, 128)));
        assert_eq!(parse_color("color(srgb-linear 1 0 0)"), Some(Color::rgb(255, 0, 0)));
        close(parse_color("color(srgb-linear 0.5 0.5 0.5)"), 188, 188, 188, 3);
        assert_eq!(parse_color("color(display-p3 1 1 0)"), Some(Color::rgb(255, 255, 0)));
        assert_eq!(parse_css_color("color(srgb 50% 0% 0%)"), Some(Color::rgb(128, 0, 0)));

        for bad in [
            "hwb(0 20)",
            "hwb(0 50% 50% 50%)",
            "lab(0 0)",
            "lch(50 20)",
            "oklab()",
            "oklch(1 2)",
            "color(foo 1 0 0)",
            "color(srgb 1 0)",
            "color(srgb 1 0 0 /)",
            "color(srgb 1 0 0 / 50% extra)",
            "oklab(1 0 0 0)",
        ] {
            assert_eq!(parse_color(bad), None, "expected invalid modern color: {bad}");
        }

        let css = ".a { color: hwb(120 0% 0%); background: linear-gradient(90deg, oklch(0.62796 0.25768 29.23), color(srgb 0 0 1)); }";
        let st = styles_for(css, "<div class='a'></div>");
        assert_eq!(st[0].color, Color::rgb(0, 255, 0));
        let g = match &st[0].background_layers[0].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected gradient, got {other:?}"),
        };
        close(Some(g.stops[0].color), 255, 0, 0, 8);
        assert_eq!(g.stops[1].color, Color::rgb(0, 0, 255));
    }

    #[test]
    fn css_variables_in_gradients_shadows_transforms_urls_and_env_fallback() {
        let css = "\
            :root { --c1: #ff0000; --c2: #0000ff; --ang: 90deg; --blur: 4px; \
                    --img: url(pic.png); --red: red; --stop: 50%; --tr: translateX(10px); \
                    --sh: drop-shadow(0 0 5px var(--red)); } \
            .a { background: linear-gradient(var(--ang), var(--c1) var(--stop), var(--c2)); \
                 box-shadow: 0 0 var(--blur) var(--c1); transform: var(--tr) scale(2); \
                 border: 1px solid var(--c1); } \
            .b { background-image: var(--img); filter: var(--sh); } \
            .c { background-image: url(var(--missing, fallback.png)); } \
            .d { padding-top: env(safe-area-inset-top, 10px); margin-top: env(safe-area-inset-top); \
                 margin-left: env(unknown-env, 7px); margin-right: env(unknown-env, var(--gap)); \
                 --gap: 5px; } \
            .e { padding-top: 9px; padding-top: env(unknown-env); } \
            .f { width: calc(100px + env(safe-area-inset-left)); }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>",
        );
        let a = &st[0];
        let g = match &a.background_layers[0].image {
            BackgroundImage::Gradient(g) => g,
            other => panic!("expected gradient, got {other:?}"),
        };
        assert_eq!(g.angle_deg, 90.0);
        assert_eq!(g.stops[0].color, Color::rgb(255, 0, 0));
        assert!((g.stops[0].offset - 0.5).abs() < 1e-4);
        assert_eq!(g.stops[1].color, Color::rgb(0, 0, 255));
        assert_eq!(a.box_shadows.len(), 1);
        assert_eq!((a.box_shadows[0].offset_x, a.box_shadows[0].offset_y, a.box_shadows[0].blur), (0.0, 0.0, 4.0));
        assert_eq!(a.box_shadows[0].color, Color::rgb(255, 0, 0));
        assert_eq!(a.transform.translate_x_px, 10.0);
        assert_eq!(a.transform.scale, 2.0);
        assert_eq!(a.border_top_color, Color::rgb(255, 0, 0));
        assert_eq!(a.border_top_width, 1.0);

        let b = &st[1];
        assert_eq!(b.background_layers[0].image, BackgroundImage::Url("pic.png".to_string()));
        assert_eq!(b.filter_functions.len(), 1);
        match b.filter_functions[0] {
            FilterFunction::DropShadow(s) => {
                assert_eq!(s.blur, 5.0);
                assert_eq!(s.color, Color::rgb(255, 0, 0));
            }
            _ => panic!("expected drop-shadow"),
        }
        assert_eq!(b.drop_shadow.unwrap().color, Color::rgb(255, 0, 0));

        assert_eq!(st[2].background_layers[0].image, BackgroundImage::Url("fallback.png".to_string()));
        let d = &st[3];
        assert_eq!(d.padding_top, 10.0);
        assert_eq!(d.margin_top, 0.0, "known safe-area env resolves to 0px");
        assert_eq!(d.margin_left, 7.0);
        assert_eq!(d.margin_right, 5.0);
        assert_eq!(st[4].padding_top, 0.0, "unresolved env behaves like unset");
        let w = st[5].width.as_ref().expect("width parsed");
        assert!((resolve_length(w, 16.0, 16.0, 0.0, vp()) - 100.0).abs() < 0.01);
    }

    #[test]
    fn content_attr_strings_counters_and_quotes() {
        let css = "\
            .x::before { content: '[' attr(data-label) ']'; } \
            .y::before { content: 'a' 'b' / 'alt'; } \
            .z::before { content: '\\2014'; } \
            .n::before { content: none; } \
            .e::before { content: open-quote; } \
            .q::before { content: attr(missing); } \
            .c { counter-reset: item 4; content: counter(item); } \
            .ct { counter-reset: a 1 b 2; counter-increment: a; counter-set: none; } \
            .ci { counter-increment: item 3; counter-reset: none; }";
        let sheet = parse_stylesheet(css);
        let doc = html::parse(
            "<html><body><div class='x' data-label='Hi'>x</div><div class='y'></div>\
             <div class='z'></div><div class='n'></div><div class='e'></div>\
             <div class='q'></div><div class='c'></div><div class='ct'></div>\
             <div class='ci'></div></body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let sheets = std::slice::from_ref(&sheet);
        let hs = compute_style(html_el, &ComputedStyle::initial(), sheets, 16.0, vp(), &[]);
        let bs = compute_style(body, &hs, sheets, 16.0, vp(), &[html_el]);
        let divs: Vec<_> = body.elements().collect();
        let anc = [html_el, body];
        let styles: Vec<_> = divs
            .iter()
            .map(|el| compute_style(el, &bs, sheets, 16.0, vp(), &anc))
            .collect();
        let pseudo_before = |idx: usize| {
            compute_pseudo_style(divs[idx], &styles[idx], sheets, 16.0, vp(), &anc, Pseudo::Before)
        };
        assert_eq!(pseudo_before(0).unwrap().content.as_deref(), Some("[Hi]"));
        assert_eq!(pseudo_before(1).unwrap().content.as_deref(), Some("ab"));
        assert_eq!(pseudo_before(2).unwrap().content.as_deref(), Some("\u{2014}"));
        assert!(pseudo_before(3).is_none(), "content: none removes pseudo-element");
        assert_eq!(pseudo_before(4).unwrap().content.as_deref(), Some("\u{201C}"));
        assert_eq!(pseudo_before(5).unwrap().content.as_deref(), Some(""));

        assert_eq!(styles[6].counter_reset, vec![("item".to_string(), 4)]);
        assert_eq!(styles[6].content.as_deref(), Some("4"));
        assert_eq!(
            styles[7].counter_reset,
            vec![("a".to_string(), 1), ("b".to_string(), 2)]
        );
        assert_eq!(styles[7].counter_increment, vec![("a".to_string(), 1)]);
        assert!(styles[7].counter_set.is_empty());
        assert_eq!(styles[8].counter_increment, vec![("item".to_string(), 3)]);
        assert!(styles[8].counter_reset.is_empty());
    }

    #[test]
    fn font_shorthand_full_variant_and_line_height_units() {
        let css = "\
            .a { font: italic small-caps 700 20px/1.5 'Open Sans', sans-serif; } \
            .b { font: 16px/24px Arial, sans-serif; } \
            .c { font: normal normal bold 1.2em/normal Georgia; } \
            .d { font-variant: small-caps; } \
            .e { font-variant: normal; } \
            .f { font: status-bar; } \
            .g { font: bogus; } \
            .k { line-height: 0.5; } \
            .l { line-height: -1; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='k'></div><div class='l'></div>",
        );
        let a = &st[0];
        assert_eq!(a.font_size, 20.0);
        assert!(a.italic && a.bold);
        assert_eq!(a.font_family.as_deref(), Some("open sans"));
        assert_eq!(a.font_variant, vec!["small-caps"]);
        assert!((a.line_height_mult - 1.5).abs() < 1e-4);
        assert_eq!(a.line_height_px, None, "unitless line-height stays unitless");

        let b = &st[1];
        assert_eq!(b.font_size, 16.0);
        assert!(!b.italic && !b.bold);
        assert_eq!(b.font_family.as_deref(), Some("arial"));
        assert_eq!(b.line_height_px, Some(24.0));
        assert!(b.font_variant.is_empty());

        let c = &st[2];
        assert!((c.font_size - 19.2).abs() < 0.01);
        assert!(c.bold && !c.italic);
        assert_eq!(c.font_family.as_deref(), Some("georgia"));
        assert_eq!(c.line_height_px, None);
        assert!((c.line_height_mult - 1.5).abs() < 1e-4);

        assert_eq!(st[3].font_variant, vec!["small-caps"]);
        assert!(st[4].font_variant.is_empty());
        let f = &st[5];
        assert_eq!(f.font_size, 13.0);
        assert_eq!(f.font_family, None);
        assert!(!f.italic && !f.bold);
        let g = &st[6];
        assert_eq!(g.font_size, 16.0);
        assert_eq!(g.font_family, None);
        assert_eq!(st[7].line_height_mult, 0.5);
        assert_eq!(st[7].line_height_px, None);
        assert!((st[8].line_height_mult - 1.5).abs() < 1e-4, "negative unitless line-height ignored");

        let h = parent_and_child_styles(
            ".h { font-size: 20px; line-height: 1.5; } .h .hu { font-size: 40px; }",
            "<div class='h'><span class='hu'></span></div>",
        );
        assert_eq!(h[0].line_height_px, None);
        assert!((h[1].line_height_mult - 1.5).abs() < 1e-4, "unitless multiplies child font");
        assert_eq!(h[1].line_height_px, None);

        let i = parent_and_child_styles(
            ".i { font-size: 20px; line-height: 30px; } .i .iv { font-size: 40px; }",
            "<div class='i'><span class='iv'></span></div>",
        );
        assert_eq!(i[0].line_height_px, Some(30.0));
        assert_eq!(i[1].line_height_px, Some(30.0), "length line-height inherits computed px");
        assert!((i[1].line_height_mult - 0.75).abs() < 1e-4);

        let j = parent_and_child_styles(
            ".j { font-size: 20px; line-height: 150%; } .j .jv { font-size: 40px; }",
            "<div class='j'><span class='jv'></span></div>",
        );
        assert_eq!(j[0].line_height_px, Some(30.0));
        assert_eq!(j[1].line_height_px, Some(30.0));
        assert!((j[1].line_height_mult - 0.75).abs() < 1e-4);
    }

    #[test]
    fn whitespace_text_wrap_overflow_user_select_and_vendor_aliases() {
        let css = "\
            .a { white-space: break-spaces; } \
            .b { white-space: collapse nowrap; } \
            .c { white-space: preserve wrap; } \
            .d { text-wrap: balance; } \
            .e { text-wrap: nowrap; } \
            .f { text-overflow: ellipsis; } \
            .g { text-overflow: clip; } \
            .h { text-overflow: bogus; } \
            .i { user-select: none; } \
            .j { -webkit-user-select: text; } \
            .k { appearance: none; } \
            .l { -webkit-appearance: button; } \
            .m { touch-action: pan-y; } \
            .n { touch-action: manipulation; } \
            .o { will-change: transform, opacity; } \
            .p { will-change: auto; } \
            .q { -webkit-text-size-adjust: 100%; } \
            .r { -webkit-text-size-adjust: none; } \
            .s { -webkit-line-clamp: 3; } \
            .t { -webkit-line-clamp: none; } \
            .u { display: -webkit-box; -webkit-line-clamp: 2; overflow: hidden; } \
            .v { -webkit-transform: translateX(4px); filter: drop-shadow(0 0 2px red); -webkit-user-select: none; } \
            .w { -webkit-text-fill-color: #123456; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div>\
             <div class='d'></div><div class='e'></div><div class='f'></div>\
             <div class='g'></div><div class='h'></div><div class='i'></div>\
             <div class='j'></div><div class='k'></div><div class='l'></div>\
             <div class='m'></div><div class='n'></div><div class='o'></div>\
             <div class='p'></div><div class='q'></div><div class='r'></div>\
             <div class='s'></div><div class='t'></div><div class='u'></div>\
             <div class='v'></div><div class='w'></div>",
        );
        assert!(st[0].preserve_whitespace && !st[0].nowrap);
        assert_eq!(st[0].text_wrap, TextWrap::Wrap);
        assert!(!st[1].preserve_whitespace && st[1].nowrap);
        assert_eq!(st[1].text_wrap, TextWrap::Nowrap);
        assert!(st[2].preserve_whitespace && !st[2].nowrap);
        assert_eq!(st[3].text_wrap, TextWrap::Balance);
        assert!(!st[3].nowrap);
        assert_eq!(st[4].text_wrap, TextWrap::Nowrap);
        assert!(st[4].nowrap);
        assert_eq!(st[5].text_overflow, TextOverflow::Ellipsis);
        assert_eq!(st[6].text_overflow, TextOverflow::Clip);
        assert_eq!(st[7].text_overflow, TextOverflow::Clip);
        assert_eq!(st[8].user_select, UserSelect::None);
        assert_eq!(st[9].user_select, UserSelect::Text);
        assert_eq!(st[10].appearance, Appearance::None);
        assert_eq!(st[11].appearance, Appearance::Button);
        assert_eq!(st[12].touch_action, TouchAction::PanY);
        assert_eq!(st[13].touch_action, TouchAction::Manipulation);
        assert_eq!(st[14].will_change, vec!["transform", "opacity"]);
        assert!(st[15].will_change.is_empty());
        assert_eq!(st[16].text_size_adjust, Some(100.0));
        assert_eq!(st[17].text_size_adjust, None);
        assert_eq!(st[18].line_clamp, Some(3));
        assert_eq!(st[19].line_clamp, None);
        assert_eq!(st[20].display, Display::Flex);
        assert_eq!(st[20].line_clamp, Some(2));
        assert_eq!((st[20].overflow_x, st[20].overflow_y), (Overflow::Hidden, Overflow::Hidden));
        assert_eq!(st[21].transform.translate_x_px, 4.0);
        assert!(st[21].drop_shadow.is_some());
        assert_eq!(st[21].user_select, UserSelect::None);
        assert_eq!(st[22].color, Color::rgb(0x12, 0x34, 0x56));

        let pc = parent_and_child_styles(
            ".p { user-select: none; text-wrap: balance; -webkit-text-size-adjust: 90%; text-overflow: ellipsis; } .p .child {}",
            "<div class='p'><span class='child'></span></div>",
        );
        assert_eq!(pc[1].user_select, UserSelect::None);
        assert_eq!(pc[1].text_wrap, TextWrap::Balance);
        assert_eq!(pc[1].text_size_adjust, Some(90.0));
        assert_eq!(pc[1].text_overflow, TextOverflow::Clip, "text-overflow is not inherited");
    }

    #[test]
    fn all_property_and_wide_keywords_for_new_fields() {
        let css = "\
            .a { color: #ff0000; margin: 10px; padding: 5px; border: 2px solid #00ff00; \
                 font: italic bold 20px/1.5 Arial; background: #0000ff; object-fit: cover; \
                 text-wrap: nowrap; user-select: none; transition: opacity 1s; \
                 will-change: transform; -webkit-line-clamp: 2; } \
            .a.reset { all: initial; } \
            .inh-parent { color: #112233; font-size: 20px; margin: 8px; background: #445566; \
                          display: flex; object-fit: contain; text-wrap: nowrap; user-select: none; \
                          transition: opacity .4s linear; } \
            .inh-parent .inh { all: inherit; } \
            .unset-parent { color: #112233; font-size: 20px; margin: 8px; background: #445566; \
                            object-fit: contain; text-wrap: nowrap; } \
            .unset-parent .uns { all: unset; } \
            .w1 { object-fit: cover; } .w1 .c1 { object-fit: inherit; } .w1 .c2 { object-fit: initial; } \
            .w3 { transition: opacity 1s; transition: unset; } \
            .w4 { will-change: transform; will-change: unset; } \
            .w5 { text-wrap: nowrap; text-wrap: unset; } \
            .w6 { user-select: none; user-select: initial; } \
            .w7 { object-position: 1px 2px; object-position: initial; }";
        let mut st = styles_for(
            css,
            "<div class='a'></div><div class='a reset'></div>\
             <div class='w3'></div><div class='w4'></div><div class='w5'></div>\
             <div class='w6'></div><div class='w7'></div>",
        );
        let a = &st[0];
        assert_eq!(a.color, Color::rgb(255, 0, 0));
        assert_eq!(a.margin_top, 10.0);
        assert_eq!(a.background, Some(Color::rgb(0, 0, 255)));
        assert_eq!(a.object_fit, ObjectFit::Cover);
        assert_eq!(a.text_wrap, TextWrap::Nowrap);
        assert_eq!(a.user_select, UserSelect::None);
        assert_eq!(a.transitions.len(), 1);
        assert_eq!(a.will_change, vec!["transform"]);
        assert_eq!(a.line_clamp, Some(2));

        let reset = &st[1];
        let init = ComputedStyle::initial();
        assert_eq!(reset.color, init.color);
        assert_eq!(reset.margin_top, 0.0);
        assert_eq!(reset.padding_left, 0.0);
        assert_eq!(reset.border_width, 0.0);
        assert_eq!(reset.font_size, 16.0);
        assert!(!reset.bold && !reset.italic);
        assert_eq!(reset.font_family, None);
        assert_eq!(reset.background, None);
        assert_eq!(reset.object_fit, ObjectFit::Fill);
        assert_eq!(reset.text_wrap, TextWrap::Wrap);
        assert!(!reset.nowrap);
        assert_eq!(reset.user_select, UserSelect::Auto);
        assert!(reset.transitions.is_empty());
        assert!(reset.will_change.is_empty());
        assert_eq!(reset.line_clamp, None);
        assert_eq!(reset.line_height_mult, 1.5);
        assert_eq!(reset.line_height_px, None);

        let inh = parent_and_child_styles(
            ".p { color: #112233; font-size: 20px; margin: 8px; background: #445566; display: flex; \
                  object-fit: contain; text-wrap: nowrap; user-select: none; transition: opacity .4s linear; } \
             .p .child { all: inherit; }",
            "<div class='p'><span class='child'></span></div>",
        );
        let ch = &inh[1];
        assert_eq!(ch.color, Color::rgb(0x11, 0x22, 0x33));
        assert_eq!(ch.font_size, 20.0);
        assert_eq!(ch.margin_top, 8.0);
        assert_eq!(ch.background, Some(Color::rgb(0x44, 0x55, 0x66)));
        assert_eq!(ch.display, Display::Flex);
        assert_eq!(ch.object_fit, ObjectFit::Contain);
        assert_eq!(ch.text_wrap, TextWrap::Nowrap);
        assert_eq!(ch.user_select, UserSelect::None);
        assert_eq!(ch.transitions.len(), 1);
        assert_eq!(ch.transitions[0].duration_ms, 400.0);

        let uns = parent_and_child_styles(
            ".p { color: #112233; font-size: 20px; margin: 8px; background: #445566; \
                  object-fit: contain; text-wrap: nowrap; } .p .child { all: unset; }",
            "<div class='p'><span class='child'></span></div>",
        );
        let u = &uns[1];
        assert_eq!(u.color, Color::rgb(0x11, 0x22, 0x33));
        assert_eq!(u.font_size, 20.0);
        assert_eq!(u.margin_top, 0.0);
        assert_eq!(u.background, None);
        assert_eq!(u.object_fit, ObjectFit::Fill);
        assert_eq!(u.text_wrap, TextWrap::Nowrap, "text-wrap is inherited");

        let pc = parent_and_child_styles(
            ".w1 { object-fit: cover; } .w1 .c1 { object-fit: inherit; } .w1 .c2 { object-fit: initial; }",
            "<div class='w1'><span class='c1'></span><span class='c2'></span></div>",
        );
        assert_eq!(pc[1].object_fit, ObjectFit::Cover);
        assert_eq!(pc[2].object_fit, ObjectFit::Fill);

        let w3 = &st[2];
        assert!(w3.transitions.is_empty());
        assert_eq!(w3.transition_properties, vec!["all"]);
        assert!(st[3].will_change.is_empty());
        assert_eq!(st[4].text_wrap, TextWrap::Wrap);
        assert!(!st[4].nowrap);
        assert_eq!(st[5].user_select, UserSelect::Auto);
        assert_eq!(st[6].object_position, (Length::Percent(50.0), Length::Percent(50.0)));
        // Avoid unused-mut warning while retaining the mutable helper result.
        let _ = &mut st;
    }

    // ---- Parser and cascade robustness ----

    #[test]
    fn at_rule_comments_strings_nesting_and_skipped_rules() {
        let css = r#"
            @charset "utf-8";
            @import url("x;y.css") layer(base);
            @namespace svg url(x);
            @container sidebar (min-width: 400px) { .ignored { color: #ff0000; } }
            @property --x { syntax: "<color>"; inherits: false; initial-value: red; }
            @font-face { font-family: "Test"; src: url("/t.ttf"); }
            @-webkit-keyframes spin { from { opacity: 0 } to { opacity: 1 } }
            @keyframes bob { 0%, 100% { transform: translateY(0) } 50% { transform: translateY(-10px) } }
            /* comment with } and ; inside */
            .str { content: "a;b}c /* keep */"; color: #112233; }
            @media screen and (min-width: 100px) {
                @supports (display: grid) {
                    @layer inner { .deep { color: #445566; } }
                }
            }
            @media screen { @media (width >= 500px) { .nested { color: #778899; } } }
            .after { color: #abcdef; }
        "#;
        let sheet = parse_stylesheet_with_viewport(css, Viewport { width: 800.0, height: 600.0 });
        assert_eq!(sheet.font_faces.len(), 1);
        assert_eq!(sheet.font_faces[0].family, "Test");
        assert_eq!(sheet.font_faces[0].url, "/t.ttf");
        let kf_names: Vec<&str> = sheet.keyframes.iter().map(|k| k.name.as_str()).collect();
        assert!(kf_names.contains(&"spin"));
        assert!(kf_names.contains(&"bob"));
        assert_eq!(sheet.layers, vec!["inner"]);
        let classes: Vec<String> = sheet
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes.join("."))
            .collect();
        assert_eq!(classes, vec!["str", "deep", "nested", "after"]);
        let str_rule = &sheet.rules[0];
        assert_eq!(str_rule.selector.parts[0].classes, vec!["str"]);
        let st = styles_for(css, "<div class='str'></div><div class='after'></div>");
        assert_eq!(st.len(), 2);
        assert_eq!(st[0].content.as_deref(), Some("a;b}c /* keep */"));
        assert_eq!(st[0].color, Color::rgb(0x11, 0x22, 0x33));
    }

    #[test]
    fn selector_escapes_in_new_pseudos_and_unchanged_dynamic_behavior() {
        let doc = html::parse(
            "<html><body>\
             <div id='e' class='foo.bar card' data-q='a b'><span data-q='a b'></span></div>\
             <div id='p'><span class='child'></span></div>\
             </body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let anc = [html_el, body];
        let e = find_id(body, "e");
        let p = find_id(body, "p");
        assert!(Selector::parse(".foo\\.bar:has([data-q='a b'])").unwrap().matches(e, &anc));
        assert!(Selector::parse(".foo\\.bar:is(.card, .missing)").unwrap().matches(e, &anc));
        assert!(Selector::parse("#p:not(:has(.missing))").unwrap().matches(p, &anc));
        // Existing dynamic pseudo behavior remains parseable but non-matching.
        for s in ["div:focus", "div:focus-visible", "div:target", "div:hover"] {
            let sel = Selector::parse(s).unwrap();
            assert!(!sel.matches(e, &anc), "{s}");
        }
        assert!(Selector::parse(".card:hover").unwrap().matches(e, &anc) == false);
        // With the hover annotation hook the same selector matches.
        let hover_doc = html::parse("<html><body><div class='card' data-foren-hovered></div></body></html>");
        let h_html = hover_doc.find("html").unwrap();
        let h_body = hover_doc.find("body").unwrap();
        let h_div = hover_doc.find("div").unwrap();
        assert!(Selector::parse(".card:hover").unwrap().matches(h_div, &[h_html, h_body]));
    }

    #[test]
    fn supports_nested_not_and_or_combinations() {
        let css = "\
            @supports ((display: grid) and (not (display: bogus))) { .a { color: red; } } \
            @supports ((object-fit: bogus) or (object-fit: contain)) { .b { color: red; } } \
            @supports (not (object-fit: bogus)) and (display: block) { .c { color: red; } } \
            @supports not ((display: bogus) or (color: bogus)) { .d { color: red; } } \
            @supports (unknown: 1) or (color: bogus) { .no1 { color: red; } } \
            @supports (display: flex) and ((color: bogus) or (margin: 1px)) { .e { color: red; } }";
        let sheet = parse_stylesheet(css);
        let classes: Vec<String> = sheet
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes.join("."))
            .collect();
        assert_eq!(classes, vec!["a", "b", "c", "d", "e"]);
    }

    #[test]
    fn form_disabled_fieldset_and_placeholder_edge_cases() {
        let doc = html::parse(
            "<html><body>\
             <fieldset disabled id='fs'><legend id='leg'><input id='inleg'></legend>\
               <input id='infs'><button id='bfs'></button></fieldset>\
             <select><optgroup disabled><option id='opt'>O</option></optgroup></select>\
             <input id='ph-empty' placeholder=''>\
             <input id='ph-bool' placeholder>\
             <input id='ph-ws' placeholder=' '>\
             <input id='ph-num' type='number' placeholder='1'>\
             <input id='ph-chk' type='checkbox' placeholder='x'>\
             </body></html>",
        );
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let fs = find_id(body, "fs");
        let leg = find_id(body, "leg");
        let anc_fs = [html_el, body, fs];
        let anc_fs_leg = [html_el, body, fs, leg];
        let anc_body = [html_el, body];
        let m = |s: &str, el: &Element, anc: &[&Element]| {
            Selector::parse(s)
                .unwrap_or_else(|| panic!("parse {s}"))
                .matches(el, anc)
        };
        assert!(m("fieldset:disabled", fs, &anc_body));
        assert!(!m("fieldset:enabled", fs, &anc_body));
        assert!(!m("legend:disabled", leg, &anc_fs));
        assert!(m("input:enabled", find_id(body, "inleg"), &anc_fs_leg));
        assert!(!m("input:disabled", find_id(body, "inleg"), &anc_fs_leg));
        assert!(m("input:disabled", find_id(body, "infs"), &anc_fs));
        assert!(!m("input:enabled", find_id(body, "infs"), &anc_fs));
        assert!(m("button:disabled", find_id(body, "bfs"), &anc_fs));
        let _ = (html_el, anc_fs);
        // The disabled optgroup's option is disabled (find optgroup parent).
        let opt = find_id(body, "opt");
        let optgroup = doc.find("optgroup").unwrap();
        let sel = body.elements().find(|e| e.name == "select").unwrap();
        let opt_anc = [html_el, body, sel, optgroup];
        assert!(m("option:disabled", opt, &opt_anc));
        assert!(!m("option:enabled", opt, &opt_anc));

        for id in ["ph-empty", "ph-bool", "ph-num", "ph-chk"] {
            assert!(
                !m("input:placeholder-shown", find_id(body, id), &anc_body),
                "{id} must not be placeholder-shown"
            );
        }
        assert!(m("input:placeholder-shown", find_id(body, "ph-ws"), &anc_body));
    }

    #[test]
    fn font_shorthand_invalid_rolls_back_previous_and_requires_family() {
        let css = "\
            .a { font: italic bold 20px/1.5 Georgia; font: 30px; } \
            .b { font: 16px Arial; font: bogus; font: 12px; } \
            .c { font: italic 1em/normal sans-serif; } \
            .d { font: 700 20px/2 'My Font'; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div><div class='d'></div>",
        );
        let a = &st[0];
        assert_eq!(a.font_size, 20.0);
        assert!(a.italic && a.bold);
        assert_eq!(a.font_family.as_deref(), Some("georgia"));
        assert_eq!(a.line_height_px, None, "unitless line-height remains a factor");
        assert!((a.line_height_mult - 1.5).abs() < 1e-4);
        let b = &st[1];
        assert_eq!(b.font_size, 16.0);
        assert_eq!(b.font_family.as_deref(), Some("arial"));
        let c = &st[2];
        assert_eq!(c.font_size, 16.0);
        assert!(c.italic && !c.bold);
        assert_eq!(c.font_family, None, "generic sans-serif maps to no family");
        assert_eq!(c.line_height_px, None);
        assert!((c.line_height_mult - 1.5).abs() < 1e-4);
        let d = &st[3];
        assert_eq!(d.font_size, 20.0);
        assert!(d.bold && !d.italic);
        assert_eq!(d.font_family.as_deref(), Some("my font"));
        assert_eq!(d.line_height_px, None);
        assert!((d.line_height_mult - 2.0).abs() < 1e-4);
    }

    #[test]
    fn media_not_precedence_and_grouped_conditions() {
        let css = "\
            @media not (width >= 700px) and (height <= 600px) { .no { color: red; } } \
            @media not ((width >= 700px) and (height <= 600px)) { .grp { color: red; } } \
            @media (not (width < 700px)) and (height >= 650px) { .yes { color: red; } }";
        let wide = parse_stylesheet_with_viewport(css, Viewport { width: 800.0, height: 700.0 });
        let classes: Vec<&str> = wide
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes[0].as_str())
            .collect();
        assert_eq!(classes, vec!["grp", "yes"], "not binds tighter than and");

        let narrow = parse_stylesheet_with_viewport(css, Viewport { width: 600.0, height: 600.0 });
        let nc: Vec<&str> = narrow
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes[0].as_str())
            .collect();
        // not(false) and true => true; grouped not(false and true) => true;
        // (not(false)) and height>=650 => false.
        assert_eq!(nc, vec!["no", "grp"]);
    }

    #[test]
    fn supports_selector_lists_and_dry_value_validators() {
        let css = "\
            @supports selector(a, b) { .a { color: red; } } \
            @supports selector(p::before) { .b { color: red; } } \
            @supports selector(div::before::after) { .bad1 { color: red; } } \
            @supports (transform: inherit) { .d { color: red; } } \
            @supports (background: url(x.png) no-repeat red) { .e { color: red; } } \
            @supports (background: bogus) { .bad2 { color: red; } } \
            @supports (border: 2px solid red) { .f { color: red; } } \
            @supports (border: bogus) { .bad3 { color: red; } } \
            @supports (flex: 1 1 auto) { .g { color: red; } } \
            @supports (flex: bogus) { .bad4 { color: red; } } \
            @supports (text-transform: uppercase) { .h { color: red; } } \
            @supports (text-transform: bogus) { .bad5 { color: red; } } \
            @supports (border-radius: 10px / 20px) { .i { color: red; } } \
            @supports (border-radius: bogus) { .bad6 { color: red; } }";
        let sheet = parse_stylesheet(css);
        let classes: Vec<String> = sheet
            .rules
            .iter()
            .map(|r| r.selector.parts[0].classes.join("."))
            .collect();
        assert_eq!(classes, vec!["a", "b", "d", "e", "f", "g", "h", "i"]);
    }


    #[test]
    fn transform_ops_skew_matrix_and_z_index_parse() {
        let css = "\
            .a { z-index: 5; transform: scale(2, 3) translateX(10px) rotate(30deg) skewX(10deg); } \
            .b { z-index: -2; transform: matrix(1, 2, 3, 4, 5, 6); } \
            .c { z-index: auto; transform: translateY(25%) scaleY(2); } \
            .d { z-index: bogus; }";
        let st = styles_for(
            css,
            "<div class='a'></div><div class='b'></div><div class='c'></div><div class='d'></div>",
        );
        assert_eq!(st[0].z_index, Some(5));
        assert_eq!(st[1].z_index, Some(-2));
        assert_eq!(st[2].z_index, None);
        assert_eq!(st[3].z_index, None);
        assert_eq!(st[0].transform_ops.len(), 4, "ordered ops: {:?}", st[0].transform_ops);
        assert!(matches!(
            st[0].transform_ops[0],
            TransformOp::Scale { x, y } if (x - 2.0).abs() < 1e-6 && (y - 3.0).abs() < 1e-6
        ));
        assert!(matches!(
            st[0].transform_ops[1],
            TransformOp::Translate { x_px, .. } if (x_px - 10.0).abs() < 1e-6
        ));
        assert!(matches!(
            st[0].transform_ops[2],
            TransformOp::Rotate { deg } if (deg - 30.0).abs() < 1e-4
        ));
        assert!(matches!(
            st[0].transform_ops[3],
            TransformOp::Skew { x_deg, y_deg } if (x_deg - 10.0).abs() < 1e-4 && y_deg == 0.0
        ));
        // Legacy summary preserves existing additive/uniform behavior.
        assert_eq!(st[0].transform.scale, 2.0);
        assert_eq!(st[0].transform.rotate_deg, 30.0);
        assert!(matches!(
            st[1].transform_ops.as_slice(),
            [TransformOp::Matrix { a, b, c, d, .. }]
                if (*a - 1.0).abs() < 1e-6
                    && (*b - 2.0).abs() < 1e-6
                    && (*c - 3.0).abs() < 1e-6
                    && (*d - 4.0).abs() < 1e-6
        ));
        assert!(matches!(
            st[2].transform_ops.as_slice(),
            [TransformOp::Translate { y_pct, .. }, TransformOp::Scale { x: 1.0, y }]
                if (*y_pct - 25.0).abs() < 1e-6 && (*y - 2.0).abs() < 1e-6
        ));
        assert!(st[3].transform_ops.is_empty());
    }

    #[test]
    fn deeply_nested_is_stylesheet_is_bounded_and_matches_nothing() {
        let css = format!(
            "{}div{} {{ color: red; }}",
            ":is(".repeat(20_000),
            ")".repeat(20_000)
        );
        let started = std::time::Instant::now();
        let sheet = parse_stylesheet(&css);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "deeply nested :is() should parse quickly"
        );
        let doc = html::parse("<html><body><div id='target'></div></body></html>");
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let div = find_id(body, "target");
        assert!(
            sheet
                .rules
                .iter()
                .all(|rule| !rule.selector.matches(div, &[html_el, body])),
            "deeply nested :is() must not match"
        );
    }

    #[test]
    fn deeply_nested_not_and_has_are_bounded_and_match_nothing() {
        let doc = html::parse("<html><body><div id='target'></div></body></html>");
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let div = find_id(body, "target");
        for pseudo in ["not", "has"] {
            let open = format!(":{pseudo}(");
            let css = format!(
                "{}div{} {{ color: red; }}",
                open.repeat(5_000),
                ")".repeat(5_000)
            );
            let started = std::time::Instant::now();
            let sheet = parse_stylesheet(&css);
            assert!(
                started.elapsed() < std::time::Duration::from_secs(10),
                "deeply nested :{pseudo}() should parse quickly"
            );
            if pseudo == "not" {
                assert!(
                    sheet.rules.is_empty(),
                    "an invalid :not() selector should drop the rule"
                );
            }
            assert!(
                sheet
                    .rules
                    .iter()
                    .all(|rule| !rule.selector.matches(div, &[html_el, body])),
                "deeply nested :{pseudo}() must not match"
            );
        }
    }

    #[test]
    fn reasonable_nested_is_selectors_still_match() {
        let sel = Selector::parse(":is(:is(:is(:is(:is(div)))))").unwrap();
        let doc = html::parse("<html><body><div id='target'></div><span></span></body></html>");
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let div = find_id(body, "target");
        let span = body.elements().find(|e| e.name == "span").unwrap();
        assert!(sel.matches(div, &[html_el, body]));
        assert!(!sel.matches(span, &[html_el, body]));
    }

    #[test]
    fn selector_nesting_depth_limit_is_enforced() {
        let nested = |pseudo: &str, levels: usize| {
            format!(
                "{}div{}",
                format!(":{pseudo}(").repeat(levels),
                ")".repeat(levels)
            )
        };
        let doc = html::parse("<html><body><div id='target'></div></body></html>");
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let div = find_id(body, "target");

        let at_limit = Selector::parse(&nested("not", MAX_SELECTOR_NESTING))
            .expect("nesting at the limit should parse");
        assert_eq!(
            at_limit.matches(div, &[html_el, body]),
            MAX_SELECTOR_NESTING % 2 == 0
        );
        assert!(
            Selector::parse(&nested("not", MAX_SELECTOR_NESTING + 1)).is_none(),
            "nesting beyond the limit should be rejected"
        );

        let is_at_limit = Selector::parse(&nested("is", MAX_SELECTOR_NESTING))
            .expect("forgiving :is() at the limit should parse");
        assert!(is_at_limit.matches(div, &[html_el, body]));
        let is_beyond = Selector::parse(&nested("is", MAX_SELECTOR_NESTING + 1))
            .expect("forgiving :is() beyond the limit stays parseable");
        assert!(!is_beyond.matches(div, &[html_el, body]));
    }

    #[test]
    fn deeply_nested_supports_conditions_are_bounded() {
        let started = std::time::Instant::now();
        for levels in [20_000usize, 20_001] {
            let css = format!(
                "@supports {} (display: flex) {{ .x {{ color: red; }} }}",
                "not ".repeat(levels)
            );
            let sheet = parse_stylesheet(&css);
            assert!(
                sheet.rules.is_empty(),
                "over-depth @supports not chain should evaluate false"
            );
        }
        let css = format!(
            "@supports {}display: flex{} {{ .x {{ color: red; }} }}",
            "(".repeat(5_000),
            ")".repeat(5_000)
        );
        let sheet = parse_stylesheet(&css);
        assert!(
            sheet.rules.is_empty(),
            "over-depth @supports parentheses should evaluate false"
        );
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "deeply nested @supports conditions should parse quickly"
        );

        let sheet = parse_stylesheet(
            "@supports not not (display: flex) { .yes { color: red; } } \
             @supports not not not (display: flex) { .no { color: red; } }",
        );
        assert_eq!(sheet.rules.len(), 1);
        assert_eq!(sheet.rules[0].selector.parts[0].classes, vec!["yes"]);
    }

    #[test]
    fn deeply_nested_media_conditions_are_bounded() {
        let started = std::time::Instant::now();
        let css = format!(
            "@media ({} (min-width: 0px)) {{ .x {{ color: red; }} }}",
            "not ".repeat(20_000)
        );
        let sheet = parse_stylesheet(&css);
        assert!(
            sheet.rules.is_empty(),
            "over-depth @media not chain should evaluate false"
        );
        let css = format!(
            "@media {}min-width: 0px{} {{ .x {{ color: red; }} }}",
            "(".repeat(5_000),
            ")".repeat(5_000)
        );
        let sheet = parse_stylesheet(&css);
        assert!(
            sheet.rules.is_empty(),
            "over-depth @media parentheses should evaluate false"
        );
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "deeply nested @media conditions should parse quickly"
        );

        let sheet = parse_stylesheet(
            "@media (not not (min-width: 0px)) { .yes { color: red; } }",
        );
        assert_eq!(sheet.rules.len(), 1);
        assert_eq!(sheet.rules[0].selector.parts[0].classes, vec!["yes"]);
    }

    #[test]
    fn deeply_nested_length_and_color_values_are_bounded() {
        let deep_length = format!(
            "{}10px{}",
            "clamp(".repeat(5_000),
            ", 1px, 2px)".repeat(5_000)
        );
        assert!(parse_length(&deep_length).is_none());

        let deep_color = format!(
            "{}red{}",
            "color-mix(in srgb, ".repeat(5_000),
            ", red)".repeat(5_000)
        );
        assert!(parse_color(&deep_color).is_none());
        assert!(
            parse_color("color-mix(in srgb, color-mix(in srgb, red, red), blue)").is_some(),
            "reasonable color-mix nesting still parses"
        );
    }

    #[test]
    fn overly_long_selector_chains_are_rejected() {
        let started = std::time::Instant::now();
        for prefix in ["div ", "div > "] {
            let long = format!("{}span", prefix.repeat(50_000));
            assert!(Selector::parse(&long).is_none());
            let css = format!("{long} {{ color: red; }}");
            let sheet = parse_stylesheet(&css);
            assert!(
                sheet.rules.is_empty(),
                "overly long selector rule should be dropped"
            );
        }
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "overly long selector chains should be rejected quickly"
        );

        let at_limit = format!("{}span", "div ".repeat(MAX_SELECTOR_PARTS - 1));
        assert!(
            Selector::parse(&at_limit).is_some(),
            "selector at the parts limit should parse"
        );
        let over_limit = format!("{}span", "div ".repeat(MAX_SELECTOR_PARTS));
        assert!(
            Selector::parse(&over_limit).is_none(),
            "selector beyond the parts limit should be rejected"
        );
    }

    #[test]
    fn reasonable_long_selector_chains_still_match() {
        let html_src = format!(
            "<html><body>{}<span id='target'></span>{}</body></html>",
            "<div>".repeat(10),
            "</div>".repeat(10)
        );
        let doc = html::parse(&html_src);
        let html_el = doc.find("html").unwrap();
        let body = doc.find("body").unwrap();
        let target = find_id(body, "target");
        let mut anc = vec![html_el, body];
        let mut node = body;
        for _ in 0..10 {
            let div = node.elements().find(|e| e.name == "div").unwrap();
            anc.push(div);
            node = div;
        }
        let descendant = Selector::parse(&format!("{}span", "div ".repeat(10))).unwrap();
        assert!(descendant.matches(target, &anc));
        let child = Selector::parse(&format!("{}span", "div > ".repeat(10))).unwrap();
        assert!(child.matches(target, &anc));
    }

    #[test]
    fn deep_dom_has_matching_is_bounded_and_safe() {
        let depth = 50_000usize;
        let mut html_src = String::with_capacity(depth * 11 + 32);
        for _ in 1..depth {
            html_src.push_str("<div>");
        }
        html_src.push_str("<div class='x'></div>");
        for _ in 0..depth - 1 {
            html_src.push_str("</div>");
        }
        let doc = html::parse(&html_src);
        let top = doc.find("div").unwrap();
        let missing = Selector::parse("div:has(.missing)").unwrap();
        assert!(!missing.matches(top, &[]));
        let too_deep = Selector::parse("div:has(.x)").unwrap();
        assert!(!too_deep.matches(top, &[]));

        let shallow = html::parse("<div><div class='x'></div></div>");
        let shallow_top = shallow.find("div").unwrap();
        let has_x = Selector::parse("div:has(.x)").unwrap();
        assert!(has_x.matches(shallow_top, &[]));
    }
}

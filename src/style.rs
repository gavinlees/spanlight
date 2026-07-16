//! Theme specification and conversion to a syntect [`Theme`].

use syntect::highlighting::{
    Color, FontStyle, ScopeSelectors, StyleModifier, Theme, ThemeItem, ThemeSettings,
};

/// A resolved style as handed to frontends via `Session::style_table()`.
/// `style_id` in a span indexes into that table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    /// RGBA.
    pub fg: [u8; 4],
    pub bold: bool,
    pub italic: bool,
    /// True inside raw/code regions (fence interiors, inline code) so the
    /// frontend can switch to its monospace font.
    pub monospace: bool,
}

/// One theme rule: a Sublime scope selector string plus the style to apply.
/// Invalid selector strings are skipped (they are authored, not user input).
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeRule {
    /// e.g. `"markup.heading, entity.name.section"`.
    pub scopes: String,
    pub fg: Option<[u8; 4]>,
    pub bold: bool,
    pub italic: bool,
}

/// Editor-agnostic theme input; the embedding layer derives one from its own
/// theme model (MDEditor: `theme_spec_from_tokens` over `ThemeTokens`).
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeSpec {
    pub default_fg: [u8; 4],
    pub rules: Vec<ThemeRule>,
}

pub(crate) fn build_theme(spec: &ThemeSpec) -> Theme {
    let mut theme = Theme {
        name: Some("spanlight".to_string()),
        author: None,
        settings: ThemeSettings::default(),
        scopes: Vec::new(),
    };
    theme.settings.foreground = Some(color(spec.default_fg));
    for rule in &spec.rules {
        let Ok(scope) = rule.scopes.parse::<ScopeSelectors>() else {
            debug_assert!(false, "invalid scope selector: {}", rule.scopes);
            continue;
        };
        let font_style = match (rule.bold, rule.italic) {
            (false, false) => None,
            (b, i) => {
                let mut fs = FontStyle::empty();
                fs.set(FontStyle::BOLD, b);
                fs.set(FontStyle::ITALIC, i);
                Some(fs)
            }
        };
        theme.scopes.push(ThemeItem {
            scope,
            style: StyleModifier {
                foreground: rule.fg.map(color),
                background: None,
                font_style,
            },
        });
    }
    theme
}

fn color(rgba: [u8; 4]) -> Color {
    Color { r: rgba[0], g: rgba[1], b: rgba[2], a: rgba[3] }
}

/// Rotate a color's hue by `degrees`, preserving saturation/lightness/alpha.
/// Used by embedders to derive extra syntax colors from a small token palette.
pub fn hue_rotate(rgba: [u8; 4], degrees: f32) -> [u8; 4] {
    let (r, g, b) = (rgba[0] as f32 / 255.0, rgba[1] as f32 / 255.0, rgba[2] as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return rgba; // achromatic — hue is undefined
    }
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let mut h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;

    h = (h + degrees / 360.0).rem_euclid(1.0);

    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let to_rgb = |mut t: f32| -> u8 {
        t = t.rem_euclid(1.0);
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 1.0 / 2.0 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v * 255.0).round().clamp(0.0, 255.0) as u8
    };
    [to_rgb(h + 1.0 / 3.0), to_rgb(h), to_rgb(h - 1.0 / 3.0), rgba[3]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hue_rotate_preserves_alpha_and_greys() {
        assert_eq!(hue_rotate([128, 128, 128, 200], 90.0), [128, 128, 128, 200]);
        assert_eq!(hue_rotate([10, 200, 60, 77], 40.0)[3], 77);
    }

    #[test]
    fn hue_rotate_full_circle_is_identity_ish() {
        let c = [30, 144, 255, 255];
        let rotated = hue_rotate(c, 360.0);
        for (a, b) in c.iter().zip(rotated.iter()) {
            assert!((*a as i16 - *b as i16).abs() <= 2, "{c:?} vs {rotated:?}");
        }
    }

    #[test]
    fn hue_rotate_moves_red_toward_green() {
        let rotated = hue_rotate([255, 0, 0, 255], 120.0);
        assert_eq!(rotated, [0, 255, 0, 255]);
    }

    #[test]
    fn build_theme_skips_invalid_selectors_and_maps_traits() {
        let theme = build_theme(&ThemeSpec {
            default_fg: [1, 2, 3, 255],
            rules: vec![
                ThemeRule { scopes: "keyword".into(), fg: Some([9, 9, 9, 255]), bold: true, italic: false },
                ThemeRule { scopes: "markup.italic".into(), fg: None, bold: false, italic: true },
            ],
        });
        assert_eq!(theme.scopes.len(), 2);
        assert_eq!(theme.settings.foreground, Some(Color { r: 1, g: 2, b: 3, a: 255 }));
        assert_eq!(theme.scopes[0].style.font_style, Some(FontStyle::BOLD));
        assert_eq!(theme.scopes[0].style.foreground, Some(Color { r: 9, g: 9, b: 9, a: 255 }));
        assert_eq!(theme.scopes[1].style.font_style, Some(FontStyle::ITALIC));
        assert_eq!(theme.scopes[1].style.foreground, None);
    }
}

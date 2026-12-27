use ab_glyph::{Font, FontRef};
use eframe::egui::{
    self, Color32, ColorImage, Context, IconData, Image, Rect, TextureHandle, pos2, vec2,
};

const FONT: &[u8] = include_bytes!("../assets/material-icons/MaterialIconsRound-Regular.otf");
const TILE: usize = 48;

#[derive(Clone, Copy)]
pub(super) enum Icon {
    Tune,
    Folder,
    Search,
    Group,
    History,
    Person,
    Swap,
    Done,
    Close,
    Settings,
    Keyboard,
    Grid,
    Facets,
    Book,
    Wheel,
    Hub,
    Monitor,
    Bulb,
    Warning,
    Visibility,
    ExpandMore,
}

// Codepoints from MaterialIconsRound-Regular.codepoints in the upstream font release.
const CODEPOINTS: [char; 21] = [
    '\u{e429}', '\u{e2c8}', '\u{e8b6}', '\u{e7ef}', '\u{e889}', '\u{e7fd}', '\u{e8d4}', '\u{e876}',
    '\u{e5cd}', '\u{e8b8}', '\u{e312}', '\u{e9b0}', '\u{e9fe}', '\u{ea19}', '\u{e8e1}', '\u{e9f4}',
    '\u{ef5b}', '\u{e90f}', '\u{e002}', '\u{e8f4}', '\u{e5cf}',
];
const ATLAS_WIDTH: usize = TILE * CODEPOINTS.len();

pub(super) struct Icons(TextureHandle);

impl Icons {
    pub(super) fn new(ctx: &Context) -> Self {
        let font = FontRef::try_from_slice(FONT).expect("Invalid embedded Material Icons font");
        let mut pixels = vec![Color32::TRANSPARENT; ATLAS_WIDTH * TILE];
        for (i, codepoint) in CODEPOINTS.iter().enumerate() {
            for (p, opacity) in mask(&font, *codepoint, TILE).into_iter().enumerate() {
                pixels[p / TILE * ATLAS_WIDTH + i * TILE + p % TILE] =
                    Color32::from_white_alpha(opacity);
            }
        }
        Self(ctx.load_texture(
            "material-icons",
            ColorImage::new([ATLAS_WIDTH, TILE], pixels),
            egui::TextureOptions::LINEAR,
        ))
    }

    pub(super) fn image(&self, icon: Icon, size: f32, color: Color32) -> Image<'static> {
        let count = CODEPOINTS.len() as f32;
        let i = icon as usize as f32;
        Image::new((self.0.id(), vec2(size, size)))
            .uv(Rect::from_min_max(
                pos2(i / count, 0.0),
                pos2((i + 1.0) / count, 1.0),
            ))
            .tint(color)
    }
}

pub(super) fn placeholder(color: Color32) -> ColorImage {
    let font = FontRef::try_from_slice(FONT).expect("Invalid embedded Material Icons font");
    let pixels = mask(&font, CODEPOINTS[Icon::Person as usize], TILE)
        .into_iter()
        .map(|alpha| Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha))
        .collect();
    ColorImage::new([TILE, TILE], pixels)
}

pub(super) fn window_icon(fill: Color32, ink: Color32) -> IconData {
    const SIZE: usize = 32;
    let font = FontRef::try_from_slice(FONT).expect("Invalid embedded Material Icons font");
    let rgba = mask(&font, CODEPOINTS[Icon::Tune as usize], SIZE)
        .into_iter()
        .enumerate()
        .flat_map(|(i, alpha)| {
            let x = i % SIZE;
            let y = i / SIZE;
            let dx = 7_usize.saturating_sub(x.min(SIZE - 1 - x));
            let dy = 7_usize.saturating_sub(y.min(SIZE - 1 - y));
            if dx * dx + dy * dy > 49 {
                [0; 4]
            } else {
                fill.lerp_to_gamma(ink, f32::from(alpha) / 255.0).to_array()
            }
        })
        .collect();
    IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    }
}

fn mask(font: &FontRef<'_>, codepoint: char, size: usize) -> Vec<u8> {
    let mut pixels = vec![0; size * size];
    let glyph = font.glyph_id(codepoint).with_scale(size as f32 * 0.84);
    let outline = font
        .outline_glyph(glyph)
        .expect("Missing embedded Material icon");
    let bounds = outline.px_bounds();
    let left = ((size as f32 - bounds.width()) / 2.0).round() as i32;
    let top = ((size as f32 - bounds.height()) / 2.0).round() as i32;
    outline.draw(|x, y, coverage| {
        let (x, y) = (left + x as i32, top + y as i32);
        if (0..size as i32).contains(&x) && (0..size as i32).contains(&y) {
            pixels[y as usize * size + x as usize] = (coverage * 255.0).round() as u8;
        }
    });
    pixels
}

#[test]
fn all_bundled_icons_rasterize() {
    let font = FontRef::try_from_slice(FONT).unwrap();
    for codepoint in CODEPOINTS {
        assert_ne!(font.glyph_id(codepoint).0, 0);
        assert!(
            mask(&font, codepoint, TILE)
                .into_iter()
                .any(|alpha| alpha > 127)
        );
    }
}

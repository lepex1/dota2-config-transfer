use eframe::egui::{Color32, Context, Rgba};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use windows::{
    Foundation::TypedEventHandler,
    UI::ViewManagement::{UIColorType, UISettings},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Accent {
    pub fill: Color32,
    pub ink: Color32,
}

impl Accent {
    pub fn from_seed(seed: Color32) -> Self {
        let rgba = Rgba::from(seed);
        let lightness = luminance(seed);
        // Lift dark system colors to a readable tone on the dark surfaces without changing the hue.
        let white = ((0.32 - lightness) / (1.0 - lightness)).max(0.14);
        let mix = |channel: f32| channel + (1.0 - channel) * white;
        let fill =
            Rgba::from_rgba_unmultiplied(mix(rgba.r()), mix(rgba.g()), mix(rgba.b()), 1.0).into();
        Self {
            fill,
            ink: Color32::from_rgb(27, 24, 28),
        }
    }
}

fn luminance(color: Color32) -> f32 {
    let c = Rgba::from(color);
    c.r() * 0.2126 + c.g() * 0.7152 + c.b() * 0.0722
}

pub(super) struct SystemAccent {
    settings: UISettings,
    subscription: Option<i64>,
    changed: Arc<AtomicBool>,
}

impl SystemAccent {
    pub fn startup_color() -> Option<Color32> {
        Self::read_color(&UISettings::new().ok()?)
    }

    pub fn new(ctx: &Context) -> Option<Self> {
        let settings = UISettings::new().ok()?;
        let changed = Arc::new(AtomicBool::new(false));
        let ctx = ctx.clone();
        let pending = Arc::clone(&changed);
        let handler = TypedEventHandler::new(move |_, _| {
            pending.store(true, Ordering::Release);
            ctx.request_repaint();
            Ok(())
        });
        let subscription = settings.ColorValuesChanged(&handler).ok();
        Some(Self {
            settings,
            subscription,
            changed,
        })
    }

    pub fn current(&self) -> Option<Color32> {
        Self::read_color(&self.settings)
    }

    fn read_color(settings: &UISettings) -> Option<Color32> {
        let c = settings.GetColorValue(UIColorType::Accent).ok()?;
        Some(Color32::from_rgb(c.R, c.G, c.B))
    }

    pub fn changed_color(&self) -> Option<Color32> {
        if self.changed.swap(false, Ordering::AcqRel) {
            self.current()
        } else {
            None
        }
    }
}

impl Drop for SystemAccent {
    fn drop(&mut self) {
        if let Some(subscription) = self.subscription {
            let _ = self.settings.RemoveColorValuesChanged(subscription);
        }
    }
}

#[test]
fn system_seed_affects_accent_with_readable_button_text() {
    let cold = Accent::from_seed(Color32::from_rgb(0, 60, 160));
    let warm = Accent::from_seed(Color32::from_rgb(180, 40, 0));
    assert!(cold.fill.b() > cold.fill.r());
    assert!(warm.fill.r() > warm.fill.b());
    for seed in [
        Color32::BLACK,
        Color32::WHITE,
        Color32::from_rgb(80, 5, 120),
    ] {
        let accent = Accent::from_seed(seed);
        let contrast = (luminance(accent.fill) + 0.05) / (luminance(accent.ink) + 0.05);
        assert!(contrast >= 4.5);
    }
}

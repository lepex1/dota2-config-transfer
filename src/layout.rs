use super::*;
#[path = "accent.rs"]
mod accent;
#[path = "icons.rs"]
mod icons;

use accent::{Accent, SystemAccent};
use egui::{Align, Button, CornerRadius, FontId, Frame, Layout, Stroke, TextStyle, Vec2, vec2};
use icons::{Icon, Icons};

const BACKGROUND: Color32 = Color32::from_rgb(19, 24, 28);
const SURFACE: Color32 = Color32::from_rgb(32, 42, 49);
const OUTLINE: Color32 = Color32::from_rgb(92, 111, 121);
const TEXT: Color32 = Color32::from_rgb(235, 239, 242);
const MUTED: Color32 = Color32::from_rgb(180, 193, 201);
const AMBER: Color32 = Color32::from_rgb(255, 200, 104);
const FALLBACK_SEED: Color32 = Color32::from_rgb(255, 154, 122);
const ACTION_SURFACE: Color32 = Color32::from_rgb(26, 34, 41);
const ACTION_ROW_BREAKPOINT: f32 = 760.0;
const WINDOW_INSET: i8 = 24;

pub(super) fn configure(ctx: &egui::Context) {
    ctx.style_mut(|style| {
        let visuals = &mut style.visuals;
        *visuals = egui::Visuals::dark();
        visuals.panel_fill = BACKGROUND;
        visuals.window_fill = SURFACE;
        visuals.extreme_bg_color = BACKGROUND;
        visuals.weak_text_color = Some(MUTED);
        visuals.widgets.noninteractive.fg_stroke.color = TEXT;
        visuals.window_corner_radius = 22.into();
        visuals.menu_corner_radius = 13.into();
        visuals.window_stroke = Stroke::new(1.0, OUTLINE);
        for (widget, surface) in [
            (&mut visuals.widgets.inactive, SURFACE),
            (&mut visuals.widgets.hovered, Color32::from_rgb(46, 61, 69)),
            (&mut visuals.widgets.active, Color32::from_rgb(57, 71, 79)),
            (&mut visuals.widgets.open, Color32::from_rgb(41, 54, 61)),
        ] {
            widget.bg_fill = surface;
            widget.weak_bg_fill = surface;
            widget.bg_stroke = Stroke::new(1.0, OUTLINE);
            widget.fg_stroke.color = TEXT;
            widget.corner_radius = 10.into();
        }
        style.spacing.item_spacing = vec2(12.0, 8.0);
        style.spacing.interact_size.y = 34.0;
        style.spacing.button_padding = vec2(12.0, 5.0);
        style.spacing.icon_width = 18.0;
        style.spacing.icon_width_inner = 12.0;
        style.spacing.scroll = egui::style::ScrollStyle::solid();
        for (kind, size) in [
            (TextStyle::Heading, 28.0),
            (TextStyle::Body, 15.0),
            (TextStyle::Button, 15.0),
        ] {
            style.text_styles.insert(kind, FontId::proportional(size));
        }
    });
}

pub(super) struct Resources {
    icons: Icons,
    system: Option<SystemAccent>,
    accent: Accent,
}

impl Resources {
    pub(super) fn new(ctx: &egui::Context) -> Self {
        let system = SystemAccent::new(ctx);
        let accent = Accent::from_seed(
            system
                .as_ref()
                .and_then(SystemAccent::current)
                .unwrap_or(FALLBACK_SEED),
        );
        let resources = Self {
            icons: Icons::new(ctx),
            system,
            accent,
        };
        resources.apply(ctx);
        resources
    }

    fn apply(&self, ctx: &egui::Context) {
        ctx.style_mut(|style| {
            let visuals = &mut style.visuals;
            visuals.selection.bg_fill = self.accent.fill;
            visuals.selection.stroke.color = self.accent.ink;
            for widget in [
                &mut visuals.widgets.hovered,
                &mut visuals.widgets.active,
                &mut visuals.widgets.open,
            ] {
                widget.bg_stroke.color = self.accent.fill;
            }
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(Arc::new(
            icons::window_icon(self.accent.fill, self.accent.ink),
        ))));
    }

    pub(super) fn sync(&mut self, ctx: &egui::Context) {
        if let Some(seed) = self.system.as_ref().and_then(SystemAccent::changed_color) {
            let accent = Accent::from_seed(seed);
            if self.accent != accent {
                self.accent = accent;
                self.apply(ctx);
            }
        }
    }

    fn button(&self, icon: Icon, caption: &str, size: Vec2, prominent: bool) -> Button<'static> {
        let text = if prominent { self.accent.ink } else { TEXT };
        let button = Button::image_and_text(
            self.icons.image(icon, 21.0, text),
            RichText::new(caption).color(text),
        )
        .min_size(size)
        .corner_radius(100);
        if prominent {
            button.fill(self.accent.fill).stroke(Stroke::NONE)
        } else {
            button
        }
    }

    pub(super) fn confirm_button(&self, caption: &str) -> Button<'static> {
        self.button(Icon::Done, caption, vec2(161.0, 46.0), true)
    }

    fn heading(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (badge, _) = ui.allocate_exact_size(vec2(42.0, 42.0), egui::Sense::hover());
            ui.painter().rect_filled(badge, 13, self.accent.fill);
            self.icons
                .image(Icon::Tune, 27.0, self.accent.ink)
                .paint_at(
                    ui,
                    egui::Rect::from_center_size(badge.center(), vec2(27.0, 27.0)),
                );
            ui.heading(RichText::new("Перенос настроек Dota 2").strong());
            ui.weak(concat!("v", env!("CARGO_PKG_VERSION")));
        });
    }
}

pub(super) fn placeholder() -> egui::ColorImage {
    icons::placeholder(MUTED)
}

pub(super) fn startup_icon() -> egui::IconData {
    let accent = Accent::from_seed(SystemAccent::startup_color().unwrap_or(FALLBACK_SEED));
    icons::window_icon(accent.fill, accent.ink)
}

fn category_tile(
    ui: &mut egui::Ui,
    resources: &Resources,
    icon: Icon,
    name: &str,
    selected: &mut bool,
) {
    let fill = if *selected {
        SURFACE.lerp_to_gamma(resources.accent.fill, 0.10)
    } else {
        SURFACE
    };
    Frame::new()
        .inner_margin(egui::Margin::symmetric(12, 4))
        .corner_radius(12)
        .fill(fill)
        .show(ui, |ui| {
            let style = ui.style_mut();
            style.wrap_mode = Some(egui::TextWrapMode::Wrap);
            style.spacing.interact_size.y = 35.0;
            for widget in [
                &mut style.visuals.widgets.inactive,
                &mut style.visuals.widgets.hovered,
                &mut style.visuals.widgets.active,
            ] {
                widget.corner_radius = CornerRadius::same(3);
                if *selected {
                    widget.bg_fill = resources.accent.fill;
                    widget.bg_stroke = Stroke::new(1.0, resources.accent.fill);
                    widget.fg_stroke.color = resources.accent.ink;
                }
            }
            let label = RichText::new(name).color(TEXT);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 35.0),
                Layout::left_to_right(Align::Center)
                    .with_main_align(Align::Min)
                    .with_main_justify(true),
                |ui| {
                    ui.add(egui::Checkbox::new(
                        selected,
                        (resources.icons.image(icon, 20.0, MUTED), label),
                    ))
                },
            );
        });
}

impl App {
    pub(super) fn show_layout(&mut self, ctx: &egui::Context, busy: bool) {
        let content_width = ctx.content_rect().width() - 2.0 * f32::from(WINDOW_INSET);
        let action_height = if content_width < ACTION_ROW_BREAKPOINT {
            112.0
        } else {
            72.0
        };
        egui::TopBottomPanel::bottom("workflow-actions")
            .min_height(action_height)
            .frame(
                Frame::new()
                    .fill(ACTION_SURFACE)
                    .inner_margin(egui::Margin::symmetric(WINDOW_INSET, 12)),
            )
            .show(ctx, |ui| self.action_bar(ui, busy));

        egui::CentralPanel::default()
            .frame(Frame::central_panel(&ctx.style()).inner_margin(WINDOW_INSET))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_enabled_ui(!busy, |ui| self.controls(ui));
                });
            });
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        let compact = ui.available_width() < 660.0;
        if compact {
            ui.spacing_mut().item_spacing.y = 6.0;
        }
        self.theme.heading(ui);
        ui.add_space(if compact { 2.0 } else { 6.0 });
        ui.horizontal(|ui| {
            ui.weak("Папка Steam");
            let field_width = (ui.available_width() - 205.0).max(100.0);
            let mut field = Frame::new()
                .stroke(Stroke::new(1.0, OUTLINE))
                .inner_margin(egui::Margin::symmetric(10, 0))
                .corner_radius(10)
                .begin(ui);
            let editing = field
                .content_ui
                .horizontal(|ui| {
                    ui.add(self.theme.icons.image(Icon::Folder, 22.0, MUTED));
                    self.edit_steam_path(ui, field_width - 44.0)
                })
                .inner;
            field.frame.stroke.color = if self.steam_error.is_some() {
                WARNING
            } else if editing.has_focus() {
                self.theme.accent.fill
            } else {
                OUTLINE
            };
            field.end(ui);
            let find =
                ui.add(
                    self.theme
                        .button(Icon::Search, "Найти аккаунты", vec2(152.0, 38.0), false),
                );
            if find.clicked()
                || (editing.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)))
            {
                self.reload(ui.ctx());
            }
        });
        self.show_steam_error(ui);
        ui.add_space(if compact { 4.0 } else { 10.0 });
        ui.horizontal_wrapped(|ui| {
            Frame::new()
                .inner_margin(4)
                .fill(SURFACE)
                .corner_radius(100)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (restore, icon, title) in [
                            (false, Icon::Group, "Между аккаунтами"),
                            (true, Icon::History, "Из резервной копии"),
                        ] {
                            let selected = self.restoring == restore;
                            let button = self.theme.button(icon, title, vec2(0.0, 34.0), selected);
                            let button = if selected {
                                button
                            } else {
                                button.frame_when_inactive(false).stroke(Stroke::NONE)
                            };
                            let response = ui.add(button);
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::WidgetType::SelectableLabel,
                                    ui.is_enabled(),
                                    selected,
                                    title,
                                )
                            });
                            if response.clicked() {
                                self.change_mode(restore);
                            }
                        }
                    });
                });
            self.avatar_button(ui);
        });
        if self.avatar_unavailable && self.avatar_download.is_none() {
            ui.weak("Некоторые аватарки недоступны.");
        }
        ui.add_space(6.0);

        let target_before = self.target;
        let width = ui.available_width();
        if self.restoring {
            self.account_card(ui, width.min(472.0), false);
            self.destination_changed(target_before);
            self.backup_picker(ui);
        } else {
            if width >= 700.0 {
                let center = 144.0;
                let card = (width - center - ui.spacing().item_spacing.x * 2.0) / 2.0;
                ui.horizontal_top(|ui| {
                    self.account_card(ui, card, true);
                    ui.allocate_ui_with_layout(
                        vec2(center, 98.0),
                        Layout::top_down(Align::Center),
                        |ui| {
                            ui.add_space(13.0);
                            self.swap_button(ui, "");
                            ui.weak("Поменять местами");
                        },
                    );
                    self.account_card(ui, card, false);
                });
            } else {
                ui.horizontal(|ui| {
                    ui.strong("Аккаунты");
                    right_aligned(ui, |ui| self.swap_button(ui, "Поменять местами"));
                });
                let card = (width - ui.spacing().item_spacing.x) / 2.0;
                ui.horizontal_top(|ui| {
                    self.account_card(ui, card, true);
                    self.account_card(ui, card, false);
                });
            }
            self.destination_changed(target_before);
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Категории").size(21.0).strong());
            ui.weak(format!(
                "{}/{}",
                self.selection.iter().filter(|enabled| **enabled).count(),
                self.selection.len()
            ));
            right_aligned(ui, |ui| {
                if ui
                    .add(
                        self.theme
                            .button(Icon::Close, "Снять все", Vec2::ZERO, false),
                    )
                    .clicked()
                {
                    self.selection.fill(false);
                }
                if ui
                    .add(
                        self.theme
                            .button(Icon::Done, "Выбрать все", Vec2::ZERO, false),
                    )
                    .clicked()
                {
                    self.selection.fill(true);
                }
            });
        });
        let count = if width >= 770.0 {
            3
        } else if width >= 480.0 {
            2
        } else {
            1
        };
        let category_icons = [
            Icon::Settings,
            Icon::Keyboard,
            Icon::Grid,
            Icon::Facets,
            Icon::Book,
            Icon::Wheel,
            Icon::Hub,
            Icon::Monitor,
            Icon::Bulb,
        ];
        for (row, group) in transfer::GROUPS.chunks(count).enumerate() {
            ui.columns(count, |columns| {
                for (column, (name, _)) in group.iter().enumerate() {
                    let index = row * count + column;
                    category_tile(
                        &mut columns[column],
                        &self.theme,
                        category_icons[index],
                        name,
                        &mut self.selection[index],
                    );
                }
            });
        }
    }

    fn action_bar(&mut self, ui: &mut egui::Ui, busy: bool) {
        if self.status.is_some() {
            egui::ScrollArea::vertical()
                .id_salt("workflow-status")
                .max_height(56.0)
                .show(ui, |ui| self.show_status(ui));
        }
        let hint = self.preview_blocker();
        let ready = !busy && hint.is_none();
        let action = |ui: &mut egui::Ui, this: &mut Self| {
            let button = this.theme.button(
                Icon::Visibility,
                if busy {
                    "Запись…"
                } else {
                    "Предпросмотр"
                },
                vec2(168.0, 44.0),
                ready,
            );
            if ui.add_enabled(ready, button).clicked() {
                this.open_preview();
            }
        };
        let notice = |ui: &mut egui::Ui, this: &Self| {
            ui.horizontal_top(|ui| {
                ui.add(this.theme.icons.image(Icon::Warning, 22.0, AMBER));
                ui.add(egui::Label::new(RichText::new(this.cloud_warning()).color(AMBER)).wrap());
            });
        };
        let feedback = |ui: &mut egui::Ui| {
            if busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.add(egui::Label::new("Создание копии и запись настроек…").wrap());
                });
            } else if let Some(hint) = hint {
                ui.add(egui::Label::new(RichText::new(hint).weak()).wrap());
            }
        };
        let compact = ui.available_width() < ACTION_ROW_BREAKPOINT;
        if compact {
            notice(ui, self);
        }
        right_aligned(ui, |ui| {
            action(ui, self);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.set_width(ui.available_width());
                if !compact {
                    notice(ui, self);
                }
                feedback(ui);
            });
        });
    }

    fn account_card(&mut self, ui: &mut egui::Ui, width: f32, source: bool) {
        Frame::new()
            .corner_radius(20)
            .fill(SURFACE)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.set_width(width - 32.0);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    self.account_field(ui, source);
                });
            });
    }

    fn account_field(&mut self, ui: &mut egui::Ui, source: bool) {
        let (label, selected, excluded) = if source {
            ("Откуда копировать", &mut self.source, self.target)
        } else {
            (
                "Куда записать",
                &mut self.target,
                if self.restoring { None } else { self.source },
            )
        };
        ui.weak(label);
        let avatar = selected.map_or(&self.placeholder, |i| &self.avatars[i]);
        let text = selected.map_or_else(|| "Выбрать аккаунт".into(), |i| self.accounts[i].label());
        let button = Button::image_and_text(
            egui::Image::new((avatar.id(), vec2(20.0, 20.0))).corner_radius(4),
            text,
        )
        .right_text(self.theme.icons.image(Icon::ExpandMore, 21.0, MUTED))
        .min_size(vec2(ui.available_width(), 36.0))
        .truncate();
        let response = ui.add_enabled(!self.accounts.is_empty(), button);
        if self.accounts.is_empty() {
            return;
        }
        if let Some(i) = *selected {
            let account = &self.accounts[i];
            response.clone().on_hover_text(format!(
                "{} · SteamID64: {}",
                account.display_name(),
                account.steam_id()
            ));
        }

        const ROW_HEIGHT: f32 = 34.0;
        const ROW_GAP: f32 = 6.0;
        const POPUP_GAP: f32 = 4.0;
        let popup = Frame::popup(ui.style()).inner_margin(6);
        let margin = popup.total_margin().sum();
        let viewport = ui.ctx().content_rect();
        let below = viewport.bottom() - response.rect.bottom() - POPUP_GAP;
        let above = response.rect.top() - viewport.top() - POPUP_GAP;
        let rows_height = |count: usize| (ROW_HEIGHT + ROW_GAP) * count as f32 - ROW_GAP;
        let full_height = rows_height(self.accounts.len());
        let wanted = full_height.min(rows_height(6));
        let opens_below = below >= wanted + margin.y || below >= above;
        let room = if opens_below { below } else { above };
        let limit = wanted.min((room - margin.y).max(ROW_HEIGHT));
        let align = if opens_below {
            egui::RectAlign::BOTTOM_START
        } else {
            egui::RectAlign::TOP_START
        };

        egui::Popup::from_toggle_button_response(&response)
            .id(egui::Id::new((
                "account-menu",
                source,
                self.account_list_generation,
            )))
            .width(response.rect.width())
            .align(align)
            .align_alternatives(&[])
            .gap(POPUP_GAP)
            .frame(popup)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(response.rect.width() - margin.x);
                ui.spacing_mut().interact_size.y = ROW_HEIGHT;
                ui.spacing_mut().item_spacing.y = ROW_GAP;
                let mut draw = |ui: &mut egui::Ui| {
                    Self::account_rows(ui, &self.accounts, &self.avatars, selected, excluded)
                };
                if limit < full_height {
                    egui::ScrollArea::vertical()
                        .max_height(limit)
                        .min_scrolled_height(limit)
                        .show(ui, draw);
                } else {
                    draw(ui);
                }
            });
    }

    fn swap_button(&mut self, ui: &mut egui::Ui, caption: &str) {
        let ready = self.source.is_some() && self.target.is_some() && self.source != self.target;
        let button = if caption.is_empty() {
            let accent = self.theme.accent;
            let ink = if ready { accent.ink } else { MUTED };
            let button = Button::image(self.theme.icons.image(Icon::Swap, 28.0, ink))
                .min_size(vec2(44.0, 44.0))
                .corner_radius(100);
            if ready {
                button.fill(accent.fill).stroke(Stroke::NONE)
            } else {
                button
            }
        } else {
            self.theme.button(Icon::Swap, caption, Vec2::ZERO, false)
        };
        let response = ui
            .add_enabled(ready, button)
            .on_hover_text("Поменять аккаунты местами");
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ready, "Поменять аккаунты местами")
        });
        if response.clicked() {
            std::mem::swap(&mut self.source, &mut self.target);
        }
    }
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;

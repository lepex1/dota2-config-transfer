use super::*;
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

struct SteamFixture(PathBuf);

impl Drop for SteamFixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn render(ctx: &egui::Context, app: &mut App) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            vec2(1000.0, 660.0),
        )),
        ..Default::default()
    };
    ctx.run(input, |ctx| {
        app.show_layout(ctx, false);
    })
}

fn menu_height(ctx: &egui::Context, app: &mut App, source: bool) -> f32 {
    let id = egui::Id::new(("account-menu", source, app.account_list_generation));
    egui::Popup::open_id(ctx, id);
    for _ in 0..3 {
        render(ctx, app);
    }
    let height = ctx.read_response(id).unwrap().rect.height();
    egui::Popup::close_all(ctx);
    height
}

#[test]
fn compact_restore_requires_fresh_consent_for_deletions() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let fixture =
        SteamFixture(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tmp/restore-ui-{stamp}")));
    let account = fixture.0.join("userdata/2");
    let backup = account.join("_backup_570_20261201_121212_123_v1");
    fs::create_dir_all(&backup).unwrap();
    fs::write(
        backup.join(".dota2-config-transfer"),
        "Dota2ConfigTransfer v1 SHA256 2\n",
    )
    .unwrap();
    let guides = account.join("570/remote/guides");
    fs::create_dir_all(&guides).unwrap();
    for i in 0..25 {
        fs::write(guides.join(format!("{i}.build")), b"guide").unwrap();
    }

    let ctx = egui::Context::default();
    configure(&ctx);
    let mut app = App::with_steam_path(&ctx, fixture.0.display().to_string());
    app.restoring = true;
    app.target = Some(0);
    app.load_backups();
    app.backup = Some(0);
    app.open_preview();
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(560.0, 440.0));
    let frame = |app: &mut App, events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                events,
                ..Default::default()
            },
            |ctx| app.confirm(ctx),
        )
    };
    for _ in 0..3 {
        frame(&mut app, vec![]);
    }
    let output = frame(&mut app, vec![]);
    let center = |label: &str| {
        let text = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => Some(t),
                _ => None,
            })
            .expect(label);
        let rect = egui::Rect::from_min_size(text.pos, text.galley.size());
        assert!(viewport.contains_rect(rect), "{label}: {rect:?}");
        rect.center()
    };
    let click = |app: &mut App, pos| {
        for pressed in [true, false] {
            frame(
                app,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
    };
    center("Удалить: 25");
    click(&mut app, center("Восстановить"));
    assert!(app.preview.is_some() && app.pending.is_none());
    click(
        &mut app,
        center("Подтверждаю удаление файлов, которых нет в копии: 25"),
    );
    assert!(app.confirm_deletions);
    app.open_preview();
    assert!(!app.confirm_deletions);
}

#[test]
fn primary_action_and_warning_fit_in_the_compact_window() {
    let ctx = egui::Context::default();
    configure(&ctx);
    let mut app = App::with_steam_path(&ctx, String::new());
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(560.0, 440.0));
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            ..Default::default()
        },
        |ctx| {
            app.show_layout(ctx, false);
        },
    );
    for (index, label) in [
        app.cloud_warning(),
        "Предпросмотр",
        "Сначала найдите аккаунты Steam.",
    ]
    .into_iter()
    .enumerate()
    {
        let text = output
            .shapes
            .iter()
            .find_map(|entry| match &entry.shape {
                egui::Shape::Text(text) if text.galley.text() == label => Some(text),
                _ => None,
            })
            .expect(label);
        assert!(
            viewport.contains_rect(egui::Rect::from_min_size(text.pos, text.galley.size())),
            "footer text {index}: position {:?}, size {:?}, viewport {viewport:?}",
            text.pos,
            text.galley.size()
        );
        assert!(text.pos.y > viewport.bottom() - 150.0, "{label}");
    }
}

#[test]
fn selected_account_keeps_light_text_and_a_visible_highlight_without_hover() {
    let ctx = egui::Context::default();
    configure(&ctx);
    ctx.style_mut(|style| {
        style.visuals.selection.bg_fill = Color32::from_rgb(135, 150, 217);
        style.visuals.selection.stroke.color = Color32::BLACK;
    });
    let visuals = ctx.style().visuals.clone();
    let highlight = visuals
        .window_fill
        .lerp_to_gamma(visuals.selection.bg_fill, 0.24);
    let output = ctx.run(Default::default(), |ctx| {
        let account = Account {
            id: 1,
            name: "Selected account".into(),
            dir: PathBuf::new(),
        };
        let avatar = ctx.load_texture("test-avatar", placeholder(), Default::default());
        egui::CentralPanel::default().show(ctx, |ui| {
            App::account_rows(ui, &[account], &[avatar], &mut Some(0), None);
        });
    });
    assert!(output.shapes.iter().any(|entry| matches!(&entry.shape,
        egui::Shape::Text(text) if text.galley.text() == "Selected account"
            && text.fallback_color == visuals.text_color()
    )));
    assert!(output.shapes.iter().any(|entry| matches!(&entry.shape,
        egui::Shape::Rect(rect) if rect.fill == highlight
    )));
}

#[test]
fn steam_path_retry_shows_the_error_and_restores_both_popup_heights() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tmp")
        .join(format!("steam-menu-{stamp}"));
    let fixture = SteamFixture(root);
    let add_account = |id| {
        fs::create_dir_all(fixture.0.join(format!("userdata/{id}/570"))).unwrap();
    };
    add_account(1);

    let ctx = egui::Context::default();
    configure(&ctx);
    let path = fixture.0.display().to_string();
    let mut app = App::with_steam_path(&ctx, path.clone());
    render(&ctx, &mut app);
    let old_left_height = menu_height(&ctx, &mut app, true);
    assert!(old_left_height < 100.0);

    app.steam_path = fixture.0.join("missing").display().to_string();
    app.reload(&ctx);
    assert!(app.accounts.is_empty());
    let output = render(&ctx, &mut app);
    let error = output.shapes.iter().find_map(|shape| {
        if let egui::Shape::Text(text) = &shape.shape {
            text.galley
                .text()
                .contains("Не найдена папка Steam")
                .then_some(text.pos.y)
        } else {
            None
        }
    });
    assert!(
        error.is_some_and(|y| y < 150.0),
        "Steam error must appear below the path"
    );

    for id in 2..=6 {
        add_account(id);
    }
    app.steam_path = path;
    app.reload(&ctx);
    assert!(app.steam_error.is_none());
    assert_eq!(app.accounts.len(), 6);
    render(&ctx, &mut app);
    let left = menu_height(&ctx, &mut app, true);
    let right = menu_height(&ctx, &mut app, false);
    assert!(
        left >= 220.0 && (left - right).abs() <= 1.0,
        "uneven menus: {left} / {right}"
    );
}

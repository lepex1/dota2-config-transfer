use crate::{
    avatar,
    steam::{self, Account},
    transfer::{self, Backup, Preview, Request},
};
use eframe::egui::{self, Color32, RichText, TextureHandle};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
};

#[path = "layout.rs"]
mod layout;

pub fn window_icon() -> egui::IconData {
    layout::startup_icon()
}

const WARNING: Color32 = Color32::from_rgb(235, 190, 118);
type ApplyResult = Result<PathBuf, String>;
struct AvatarDownload {
    results: Receiver<(usize, Option<egui::ColorImage>)>,
    cancelled: Arc<AtomicBool>,
}

pub fn configure(ctx: &egui::Context) {
    layout::configure(ctx);
}

fn right_aligned<R>(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), content)
            .inner
    })
    .inner
}

impl Drop for AvatarDownload {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

pub struct App {
    theme: layout::Resources,
    steam_path: String,
    steam_error: Option<anyhow::Error>,
    account_list_generation: u64,
    accounts: Vec<Account>,
    avatars: Vec<TextureHandle>,
    placeholder: TextureHandle,
    avatar_download: Option<AvatarDownload>,
    avatar_unavailable: bool,
    source: Option<usize>,
    target: Option<usize>,
    selection: transfer::Selection,
    restoring: bool,
    backups: Vec<Backup>,
    backup: Option<usize>,
    preview: Option<(Request, Preview)>,
    confirm_deletions: bool,
    pending: Option<Receiver<ApplyResult>>,
    status: Option<(String, bool)>,
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        Self::with_steam_path(ctx, steam::locate().display().to_string())
    }

    fn with_steam_path(ctx: &egui::Context, steam_path: String) -> Self {
        let mut app = Self {
            theme: layout::Resources::new(ctx),
            steam_path,
            steam_error: None,
            account_list_generation: 0,
            accounts: vec![],
            avatars: vec![],
            placeholder: ctx.load_texture(
                "avatar-placeholder",
                layout::placeholder(),
                Default::default(),
            ),
            avatar_download: None,
            avatar_unavailable: false,
            source: None,
            target: None,
            selection: transfer::ALL,
            restoring: false,
            backups: vec![],
            backup: None,
            preview: None,
            confirm_deletions: false,
            pending: None,
            status: None,
        };
        app.reload(ctx);
        app
    }

    fn reload(&mut self, ctx: &egui::Context) {
        egui::Popup::close_all(ctx);
        self.account_list_generation += 1;
        self.source = None;
        self.target = None;
        self.status = None;
        self.steam_error = None;
        self.steam_path = steam::display_path(self.steam_path.trim().trim_matches('"'));
        let root = Path::new(&self.steam_path);
        self.accounts = match steam::accounts(root) {
            Ok(accounts) => accounts,
            Err(error) => {
                self.steam_error = Some(error);
                vec![]
            }
        };
        self.avatars = self
            .accounts
            .iter()
            .map(|account| {
                avatar::cached(root, account.steam_id()).map_or_else(
                    || self.placeholder.clone(),
                    |image| {
                        ctx.load_texture(
                            format!("avatar-{}", account.id),
                            image,
                            Default::default(),
                        )
                    },
                )
            })
            .collect();
        self.avatar_download = None;
        self.avatar_unavailable = false;
        self.load_backups();
    }

    fn load_avatars(&mut self, ctx: &egui::Context) {
        let missing: Vec<_> = self
            .accounts
            .iter()
            .zip(&self.avatars)
            .enumerate()
            .filter(|(_, (_, texture))| texture.id() == self.placeholder.id())
            .map(|(i, (account, _))| (i, account.steam_id()))
            .collect();
        let (sender, receiver) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        self.avatar_unavailable = false;
        self.avatar_download = Some(AvatarDownload {
            results: receiver,
            cancelled: Arc::clone(&cancelled),
        });
        for batch in missing.chunks(missing.len().div_ceil(3).max(1)) {
            let batch = batch.to_vec();
            let sender = sender.clone();
            let cancelled = Arc::clone(&cancelled);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let agent = avatar::agent();
                for (i, id) in batch {
                    if cancelled.load(Ordering::Relaxed) {
                        break;
                    }
                    if sender.send((i, avatar::fetch(&agent, id))).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
                drop(sender);
                ctx.request_repaint();
            });
        }
    }

    fn update_avatars(&mut self, ctx: &egui::Context) {
        let Some(download) = &self.avatar_download else {
            return;
        };
        loop {
            match download.results.try_recv() {
                Ok((i, Some(image))) => {
                    self.avatars[i] = ctx.load_texture(
                        format!("avatar-{}", self.accounts[i].id),
                        image,
                        Default::default(),
                    );
                }
                Ok((_, None)) => self.avatar_unavailable = true,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.avatar_download = None;
                    break;
                }
            }
        }
    }

    fn load_backups(&mut self) {
        self.backup = None;
        self.backups.clear();
        if let Some(target) = self.target {
            match transfer::backups(&self.accounts[target]) {
                Ok(backups) => self.backups = backups,
                Err(error) => {
                    self.status = Some((
                        format!("Не удалось прочитать список копий: {error:#}"),
                        true,
                    ))
                }
            }
        }
    }

    fn account_rows(
        ui: &mut egui::Ui,
        accounts: &[Account],
        avatars: &[TextureHandle],
        selected: &mut Option<usize>,
        excluded: Option<usize>,
    ) {
        let visuals = ui.visuals_mut();
        visuals.selection.bg_fill = visuals
            .window_fill
            .lerp_to_gamma(visuals.selection.bg_fill, 0.24);
        visuals.selection.stroke.color = visuals.text_color();
        for (i, account) in accounts.iter().enumerate() {
            let disabled =
                excluded.is_some_and(|other| accounts[other].steam_id() == account.steam_id());
            let chosen = *selected == Some(i);
            let button = egui::Button::image_and_text(
                (avatars[i].id(), egui::vec2(20.0, 20.0)),
                account.display_name(),
            )
            .shortcut_text(account.id.to_string())
            .selected(chosen)
            .truncate()
            .frame_when_inactive(chosen)
            .min_size(egui::vec2(ui.available_width(), 28.0));
            if ui
                .add_enabled(!disabled, button)
                .on_disabled_hover_text("Этот Steam ID уже выбран в другом списке")
                .on_hover_text(format!(
                    "{} · SteamID64: {}",
                    account.label(),
                    account.steam_id()
                ))
                .clicked()
            {
                *selected = Some(i);
                ui.close();
            }
        }
    }

    fn edit_steam_path(&mut self, ui: &mut egui::Ui, width: f32) -> egui::Response {
        let field = egui::TextEdit::singleline(&mut self.steam_path)
            .desired_width(width)
            .frame(false)
            .min_size(egui::vec2(0.0, 38.0))
            .vertical_align(egui::Align::Center);
        let response = ui.add(field);
        if response.changed() {
            egui::Popup::close_all(ui.ctx());
            self.steam_error = None;
            self.accounts.clear();
            self.avatars.clear();
            self.avatar_download = None;
            self.avatar_unavailable = false;
            self.source = None;
            self.target = None;
            self.load_backups();
            self.status = None;
        }
        response
    }

    fn show_steam_error(&self, ui: &mut egui::Ui) {
        if let Some(error) = &self.steam_error {
            let message = if error
                .downcast_ref::<std::io::Error>()
                .is_some_and(|cause| cause.kind() == std::io::ErrorKind::NotFound)
            {
                "Не найдена папка Steam\\userdata. Проверьте путь к Steam.".into()
            } else {
                error.to_string()
            };
            ui.label(RichText::new(message).color(WARNING))
                .on_hover_text(format!("{error:#}"));
        }
    }

    fn change_mode(&mut self, restoring: bool) {
        if restoring == self.restoring {
            return;
        }
        self.restoring = restoring;
        self.status = None;
        if !self.restoring && self.source == self.target {
            self.source = None;
        }
    }

    fn avatar_button(&mut self, ui: &mut egui::Ui) {
        let loading = self.avatar_download.is_some();
        let missing = self
            .avatars
            .iter()
            .any(|texture| texture.id() == self.placeholder.id());
        if missing
            && ui
                .add_enabled(
                    !loading,
                    egui::Button::new("Загрузить аватарки").frame(false),
                )
                .on_hover_text("Запросить недостающие аватарки у Steam")
                .clicked()
        {
            self.load_avatars(ui.ctx());
        }
        if loading {
            ui.spinner();
        }
    }

    fn destination_changed(&mut self, previous_target: Option<usize>) {
        if previous_target != self.target {
            self.status = None;
            self.load_backups();
        }
    }

    fn backup_picker(&mut self, ui: &mut egui::Ui) {
        if !self.restoring || self.target.is_none() {
            return;
        }
        if self.backups.is_empty() {
            ui.label("У выбранного аккаунта нет резервных копий.");
        } else {
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("backup")
                    .width(230.0_f32.min(ui.available_width()))
                    .selected_text(
                        self.backup
                            .map_or("Выбрать дату", |i| self.backups[i].date.as_str()),
                    )
                    .show_ui(ui, |ui| {
                        for (i, backup) in self.backups.iter().enumerate() {
                            ui.selectable_value(&mut self.backup, Some(i), &backup.date)
                                .on_hover_text(backup.path.display().to_string());
                        }
                    });
                if let Some(i) = self.backup
                    && ui.button("Открыть папку копии").clicked()
                {
                    let path = &self.backups[i].path;
                    if !path.is_dir() {
                        self.load_backups();
                        self.status =
                            Some(("Папка резервной копии больше недоступна.".into(), true));
                    } else if let Err(error) =
                        std::process::Command::new("explorer.exe").arg(path).spawn()
                    {
                        self.status =
                            Some((format!("Не удалось открыть папку копии: {error}"), true));
                    }
                }
            });
        }
    }

    fn preview_blocker(&self) -> Option<&'static str> {
        if self.accounts.is_empty() {
            Some("Сначала найдите аккаунты Steam.")
        } else if self.restoring && self.target.is_none() {
            Some("Выберите аккаунт для восстановления.")
        } else if self.restoring && self.backup.is_none() {
            Some("Выберите резервную копию.")
        } else if !self.restoring
            && (self.source.is_none() || self.target.is_none() || self.source == self.target)
        {
            Some("Выберите два разных аккаунта.")
        } else if !self.selection.contains(&true) {
            Some("Выберите хотя бы одну категорию.")
        } else {
            None
        }
    }

    fn open_preview(&mut self) {
        let target = self.accounts[self.target.unwrap()].clone();
        let request = Request {
            source: if self.restoring {
                target.clone()
            } else {
                self.accounts[self.source.unwrap()].clone()
            },
            target,
            selected: self.selection,
            backup: if self.restoring {
                self.backup.map(|i| self.backups[i].clone())
            } else {
                None
            },
        };
        self.status = None;
        self.confirm_deletions = false;
        match request.preview() {
            Ok(preview) => self.preview = Some((request, preview)),
            Err(error) => self.status = Some((format!("{error:#}"), true)),
        }
    }

    fn show_status(&self, ui: &mut egui::Ui) {
        if let Some((text, is_error)) = &self.status {
            ui.add_space(8.0);
            ui.add(
                egui::Label::new(RichText::new(text).color(if *is_error {
                    WARNING
                } else {
                    Color32::LIGHT_GREEN
                }))
                .wrap()
                .selectable(true),
            );
        }
    }

    fn cloud_warning(&self) -> &'static str {
        if self.restoring {
            "Закройте Dota 2, отключите Steam Cloud для получателя и выйдите из Steam."
        } else {
            "Закройте Dota 2, отключите Steam Cloud для обоих аккаунтов и выйдите из Steam."
        }
    }

    fn confirm(&mut self, ctx: &egui::Context) {
        let Some((request, preview)) = &self.preview else {
            return;
        };
        let modal = egui::Modal::new(egui::Id::new("confirm")).show(ctx, |ui| {
            ui.set_width(520.0_f32.min(ctx.content_rect().width() - 48.0));
            let has_changes = !preview.changes.is_empty();
            let (created, replaced, deleted) = preview.counts();
            let footer = if deleted > 0 { 155.0 } else { 120.0 };
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - footer).max(100.0))
                .show(ui, |ui| {
                    ui.heading(if request.backup.is_some() {
                        "Предпросмотр восстановления"
                    } else {
                        "Предпросмотр переноса"
                    });
                    if let Some(backup) = &request.backup {
                        ui.label(format!(
                            "Копия от {} → {}",
                            backup.date,
                            request.target.label()
                        ));
                        if backup.legacy {
                            ui.colored_label(WARNING, "Старая копия без проверки целостности. Отсутствующие файлы будут пропущены.");
                        } else {
                            ui.weak("Целостность настроек в копии проверена.");
                        }
                    } else {
                        ui.label(format!(
                            "{} → {}",
                            request.source.label(),
                            request.target.label()
                        ));
                    }
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if has_changes {
                            ui.strong(format!("Создать: {created}"));
                            ui.strong(format!("Заменить: {replaced}"));
                            if deleted > 0 {
                                ui.colored_label(WARNING, format!("Удалить: {deleted}"));
                            } else {
                                ui.weak("Удалить: 0");
                            }
                        } else {
                            ui.strong("Нет изменений");
                        }
                        if preview.same > 0 {
                            ui.weak(format!("Совпадают: {}", preview.same));
                        }
                        if !preview.missing.is_empty() {
                            ui.weak(format!("Пропущено: {}", preview.missing.len()));
                        }
                    });
                    if let Some(count) = preview.hero_grids {
                        if preview.grid_unchanged() {
                            ui.label(format!("Сеток героев: {count}. Файлы уже совпадают."));
                            ui.weak("Если сетки не видны в игре, полностью перезапустите Steam.");
                        } else {
                            ui.label(format!("Сеток героев в файле: {count}"));
                        }
                    }
                    ui.separator();
                    for change in &preview.changes {
                        ui.horizontal_top(|ui| {
                            let operation = RichText::new(change.operation());
                            let operation = if change.deletes() {
                                operation.color(WARNING)
                            } else {
                                operation.weak()
                            };
                            ui.add_sized([76.0, 0.0], egui::Label::new(operation));
                            ui.label(change.path.display().to_string());
                        });
                    }
                    for path in &preview.missing {
                        ui.weak(format!("Пропустить: {}", path.display()));
                    }
                });
            ui.separator();
            if has_changes {
                ui.weak("Перед записью будет создана резервная копия получателя.");
            }
            if deleted > 0 {
                ui.checkbox(
                    &mut self.confirm_deletions,
                    RichText::new(format!("Подтверждаю удаление файлов, которых нет в копии: {deleted}"))
                        .color(WARNING),
                );
            }
            let mut action = None;
            right_aligned(ui, |ui| {
                let caption = if request.backup.is_some() {
                    "Восстановить"
                } else {
                    "Перенести"
                };
                let confirm = self.theme.confirm_button(caption);
                let can_apply = deleted == 0 || self.confirm_deletions;
                if has_changes && ui.add_enabled(can_apply, confirm).clicked() {
                    action = Some(true);
                }
                if ui
                    .button(if has_changes {
                        "Отмена"
                    } else {
                        "Закрыть"
                    })
                    .clicked()
                {
                    action = Some(false);
                }
            });
            action
        });
        if modal.inner == Some(true) {
            let (request, preview) = self.preview.take().unwrap();
            let (sender, receiver) = mpsc::channel();
            let ctx = ctx.clone();
            self.pending = Some(receiver);
            std::thread::spawn(move || {
                let _ = sender.send(
                    transfer::apply(&request, &preview).map_err(|error| format!("{error:#}")),
                );
                ctx.request_repaint();
            });
        } else if modal.inner == Some(false) || modal.should_close() {
            self.preview = None;
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.theme.sync(ctx);
        self.update_avatars(ctx);
        if let Some(pending) = &self.pending {
            let result = match pending.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Запись прервана. Проверь папку резервных копий.".into()))
                }
                Err(TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                self.pending = None;
                self.load_backups();
                self.status = Some(match result {
                    Ok(path) => (
                        format!(
                            "Файлы записаны и проверены. Резервная копия: {}",
                            path.display()
                        ),
                        false,
                    ),
                    Err(error) => (error, true),
                });
            }
        }
        let busy = self.pending.is_some();
        if busy && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        self.show_layout(ctx, busy);
        self.confirm(ctx);
    }
}

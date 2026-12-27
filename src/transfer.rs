use crate::steam::{self, Account};
#[cfg(test)]
#[path = "transfer_tests.rs"]
mod tests;
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{self, BufReader, Read, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

const CONVARS: [&str; 3] = [
    "remote/user_convars.vcfg",
    "local/cfg/user_convars_0_slot0.vcfg",
    "local/cfg/user_convars_0_slot0.vcfg_lastclouded",
];
const GUIDES: &str = "remote/guides";
const HERO_GRID: &str = "remote/cfg/hero_grid_config.json";
const BACKUP_MARKER: &str = ".dota2-config-transfer";
// The directory name distinguishes a lost manifest from a legacy backup.
const VERIFIED_SUFFIX: &str = "_v1";
pub const GROUPS: [(&str, &[&str]); 9] = [
    ("Настройки игры", &CONVARS),
    (
        "Клавиши и быстрое применение",
        &[
            "remote/user_keys.vcfg",
            "remote/cfg/dotakeys_personal.lst",
            "local/cfg/user_keys_0_slot0.vcfg",
            "local/cfg/user_keys_0_slot0.vcfg_lastclouded",
        ],
    ),
    ("Сетка героев", &[HERO_GRID]),
    ("Фасеты", &["remote/cfg/hero_facet_config.cfg"]),
    ("Сборки и гайды", &["remote/cfg/herobuilds.cfg", GUIDES]),
    ("Колесо чата", &["remote/cfg/chat.cfg"]),
    ("Контрольные группы", &["remote/scripts/control_groups.txt"]),
    ("Графика и разрешение", &["local/cfg/video.txt"]),
    (
        "Подсказки и выбор предметов",
        &[
            "remote/cfg/dismissed_help_tips.txt",
            "remote/scripts/item_suggest_preference.txt",
        ],
    ),
];
pub type Selection = [bool; GROUPS.len()];
pub const ALL: Selection = [true; GROUPS.len()];

#[derive(Clone, Debug, PartialEq)]
pub struct Backup {
    pub path: PathBuf,
    pub date: String,
    pub legacy: bool,
}

pub fn backups(account: &Account) -> Result<Vec<Backup>> {
    let mut list = Vec::new();
    for entry in fs::read_dir(&account.dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(stamp) = name.to_str().and_then(|n| n.strip_prefix("_backup_570_")) else {
            continue;
        };
        let versioned = stamp.strip_suffix(VERIFIED_SUFFIX);
        let stamp = versioned.unwrap_or(stamp);
        if !matches!(stamp.len(), 8 | 19)
            || !stamp.bytes().enumerate().all(|(i, b)| {
                if matches!(i, 8 | 15) {
                    b == b'_'
                } else {
                    b.is_ascii_digit()
                }
            })
            || !entry.file_type()?.is_dir()
        {
            continue;
        }
        let mut date = format!("{}.{}.{}", &stamp[6..8], &stamp[4..6], &stamp[..4]);
        if stamp.len() > 8 {
            date += &format!(
                "  {}:{}:{}.{}",
                &stamp[9..11],
                &stamp[11..13],
                &stamp[13..15],
                &stamp[16..]
            );
        }
        list.push(Backup {
            path: entry.path(),
            date,
            legacy: versioned.is_none(),
        });
    }
    list.sort_by(|a, b| b.path.cmp(&a.path));
    Ok(list)
}

fn metadata(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(m) => {
            ensure!(
                m.file_attributes() & 0x400 == 0,
                "Ссылка или точка подключения: {}",
                path.display()
            );
            Ok(Some(m))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| path.display().to_string()),
    }
}

fn check_dir(path: &Path) -> Result<bool> {
    let Some(m) = metadata(path)? else {
        return Ok(false);
    };
    ensure!(m.is_dir(), "Ожидалась папка: {}", path.display());
    Ok(true)
}

fn check_account(account: &Account) -> Result<()> {
    ensure!(
        check_dir(account.dir.parent().context("Нет userdata")?)? && check_dir(&account.dir)?,
        "Папка аккаунта недоступна"
    );
    check_dir(&account.dir.join("570"))?;
    Ok(())
}

fn read_config(root: &Path, rel: &Path) -> Result<Option<Vec<u8>>> {
    let mut dir = root.to_path_buf();
    for part in rel.parent().unwrap().components() {
        dir.push(part);
        if !check_dir(&dir)? {
            return Ok(None);
        }
    }
    let file = root.join(rel);
    let Some(m) = metadata(&file)? else {
        return Ok(None);
    };
    ensure!(
        m.is_file() && m.len() <= 32 * 1024 * 1024,
        "Неожиданный файл или размер: {}",
        file.display()
    );
    Ok(Some(
        fs::read(&file).with_context(|| file.display().to_string())?,
    ))
}

fn guides(root: &Path, files: &mut BTreeSet<PathBuf>) -> Result<()> {
    let path = root.join(GUIDES);
    if check_dir(&root.join("remote"))? && check_dir(&path)? {
        for item in fs::read_dir(path)? {
            let item = item?;
            if item
                .path()
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("build"))
            {
                files.insert(Path::new(GUIDES).join(item.file_name()));
            }
        }
    }
    Ok(())
}

fn config_paths(root: &Path, selection: Selection) -> Result<BTreeSet<PathBuf>> {
    let mut files = BTreeSet::new();
    for (enabled, (_, paths)) in selection.into_iter().zip(GROUPS) {
        if enabled {
            for &rel in paths {
                if rel == GUIDES {
                    guides(root, &mut files)?;
                } else {
                    files.insert(PathBuf::from(rel));
                }
            }
        }
    }
    Ok(files)
}

// Rebuild the inventory from the allowlist. Never open paths supplied by a manifest.
fn manifest(root: &Path, account_id: u32) -> Result<Vec<u8>> {
    let mut bytes = format!("Dota2ConfigTransfer v1 SHA256 {account_id}\n").into_bytes();
    for rel in config_paths(root, ALL)? {
        if let Some(data) = read_config(root, &rel)? {
            let name = rel.to_str().context("Некорректное имя файла в копии")?;
            writeln!(
                bytes,
                "{:x}  {}",
                Sha256::digest(data),
                name.replace('\\', "/")
            )?;
        }
    }
    Ok(bytes)
}

// Keep the quoted value verbatim, including VDF escape sequences and line endings.
fn nick_field(text: &str) -> Result<std::ops::Range<usize>> {
    let mut start = 0;
    let mut result = None;
    for line in text.split_inclusive('\n') {
        if let Some(after) = line.trim_start().strip_prefix("\"name\"") {
            let quoted = after.trim();
            ensure!(
                quoted.len() >= 2
                    && quoted.starts_with('"')
                    && quoted.ends_with('"')
                    && result.is_none(),
                "Неоднозначное поле name в настройках"
            );
            let pos = start + line.len() - after.trim_start().len();
            result = Some(pos..pos + quoted.len());
        }
        start += line.len();
    }
    result.context("В настройках не найдено поле name")
}

fn recipient_nick(target: &Account) -> Result<String> {
    for rel in CONVARS {
        if let Some(data) = read_config(&target.dir.join("570"), Path::new(rel))? {
            let text = std::str::from_utf8(&data)?;
            let nick = &text[nick_field(text)?];
            if nick != "\"\"" {
                return Ok(nick.to_owned());
            }
        }
    }
    ensure!(
        !target.name.is_empty() && !target.name.contains(['\n', '\r']),
        "Ник получателя неизвестен. Запусти Dota 2 под этим аккаунтом и закрой игру."
    );
    Ok(format!(
        "\"{}\"",
        target.name.replace('\\', "\\\\").replace('"', "\\\"")
    ))
}

#[derive(Debug, PartialEq)]
pub struct Change {
    pub path: PathBuf,
    before: Option<Vec<u8>>,
    after: Option<Vec<u8>>,
}

impl Change {
    pub fn deletes(&self) -> bool {
        self.after.is_none()
    }

    pub fn operation(&self) -> &'static str {
        match (&self.before, &self.after) {
            (_, None) => "Удалить",
            (None, _) => "Создать",
            _ => "Заменить",
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Preview {
    pub changes: Vec<Change>,
    pub missing: Vec<PathBuf>,
    pub same: usize,
    pub hero_grids: Option<usize>,
}

fn grid_count(data: &[u8]) -> Result<usize> {
    let json: serde_json::Value =
        serde_json::from_slice(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data))?;
    let configs = json["configs"].as_array().context("Нет списка configs")?;
    Ok(configs.len())
}

impl Preview {
    pub fn grid_unchanged(&self) -> bool {
        self.hero_grids.is_some() && !self.changes.iter().any(|c| c.path == Path::new(HERO_GRID))
    }

    pub fn counts(&self) -> (usize, usize, usize) {
        let created = self.changes.iter().filter(|c| c.before.is_none()).count();
        let deleted = self.changes.iter().filter(|c| c.deletes()).count();
        (created, self.changes.len() - created - deleted, deleted)
    }
}

#[derive(Clone)]
pub struct Request {
    pub source: Account,
    pub target: Account,
    pub backup: Option<Backup>,
    pub selected: Selection,
}

impl Request {
    pub fn preview(&self) -> Result<Preview> {
        check_account(&self.target)?;
        let dest = self.target.dir.join("570");
        let restoring = self.backup.is_some();
        let exact_restore = self.backup.as_ref().is_some_and(|b| !b.legacy);
        let from = if let Some(backup) = &self.backup {
            ensure!(
                backups(&self.target)?.contains(backup) && check_dir(&backup.path)?,
                "Копия недоступна"
            );
            if exact_restore {
                let saved = read_config(&backup.path, Path::new(BACKUP_MARKER))?
                    .context("Отсутствует манифест копии. Выберите другую копию.")?;
                ensure!(
                    saved == manifest(&backup.path, self.target.id)?,
                    "Проверка целостности не пройдена. Настройки в копии изменены или копия принадлежит другому аккаунту."
                );
            }
            backup.path.clone()
        } else {
            check_account(&self.source)?;
            ensure!(
                self.source.id != self.target.id,
                "Выбери два разных аккаунта"
            );
            let root = self.source.dir.join("570");
            ensure!(root.is_dir(), "У источника нет папки Dota 2 (570)");
            root
        };
        let mut files = config_paths(&from, self.selected)?;
        if exact_restore {
            files.extend(config_paths(&dest, self.selected)?);
        }
        let mut plan = Preview {
            changes: vec![],
            missing: vec![],
            same: 0,
            hero_grids: None,
        };
        let mut nick = None;
        let mut total = 0;
        for path in files {
            let mut after = read_config(&from, &path)?;
            if let Some(bytes) = &mut after {
                if path == Path::new(HERO_GRID) {
                    plan.hero_grids = Some(grid_count(bytes).context(
                        "Не удалось прочитать сетки героев. Проверьте hero_grid_config.json или снимите категорию «Сетка героев».",
                    )?);
                }
                if !restoring && CONVARS.iter().any(|p| Path::new(p) == path) {
                    let mut text = String::from_utf8(std::mem::take(bytes))?;
                    let field = nick_field(&text).with_context(|| path.display().to_string())?;
                    if nick.is_none() {
                        nick = Some(recipient_nick(&self.target)?);
                    }
                    text.replace_range(field, nick.as_ref().unwrap());
                    *bytes = text.into_bytes();
                }
            } else if !exact_restore {
                plan.missing.push(path);
                continue;
            }
            let before = read_config(&dest, &path)?;
            if before == after {
                if before.is_some() {
                    plan.same += 1;
                }
                continue;
            }
            total += before.as_ref().map_or(0, Vec::len) + after.as_ref().map_or(0, Vec::len);
            ensure!(
                total <= 256 * 1024 * 1024,
                "Объём изменений превышает 256 МБ"
            );
            plan.changes.push(Change {
                path,
                before,
                after,
            });
        }
        Ok(plan)
    }
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    for item in fs::read_dir(from)? {
        let item = item?;
        let src = item.path();
        let dst = to.join(item.file_name());
        let meta = metadata(&src)?.context("Содержимое папки изменилось")?;
        if meta.is_dir() {
            fs::create_dir(&dst)?;
            copy_tree(&src, &dst)?;
        } else {
            ensure!(meta.is_file(), "Необычный тип файла: {}", src.display());
            fs::copy(&src, &dst).with_context(|| src.display().to_string())?;
            let mut original = BufReader::new(File::open(&src)?);
            let mut copy = BufReader::new(File::open(&dst)?);
            let mut left = [0; 8192];
            let mut right = [0; 8192];
            loop {
                let n = original.read(&mut left)?;
                copy.read_exact(&mut right[..n])?;
                ensure!(
                    left[..n] == right[..n],
                    "Ошибка проверки копии {}",
                    src.display()
                );
                if n == 0 {
                    ensure!(
                        copy.read(&mut right)? == 0,
                        "Ошибка проверки размера {}",
                        src.display()
                    );
                    break;
                }
            }
        }
    }
    Ok(())
}

fn snapshot(target: &Account) -> Result<PathBuf> {
    let stamp = steam::timestamp();
    let tmp = target.dir.join(format!("_partial_570_{stamp}"));
    let final_dir = target
        .dir
        .join(format!("_backup_570_{stamp}{VERIFIED_SUFFIX}"));
    fs::create_dir(&tmp)?;
    let result = (|| {
        let from = target.dir.join("570");
        if check_dir(&from)? {
            copy_tree(&from, &tmp)?;
        }
        let inventory = manifest(&tmp, target.id)?;
        let mut marker = File::create_new(tmp.join(BACKUP_MARKER))?;
        marker.write_all(&inventory)?;
        marker.sync_all()?;
        drop(marker);
        fs::rename(&tmp, &final_dir)?;
        Ok::<(), anyhow::Error>(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    result?;
    Ok(final_dir)
}

fn replace(path: &Path, data: Option<&[u8]>) -> Result<()> {
    if let Some(data) = data {
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_added_extension(format!("{}.tmp", std::process::id()));
        let mut file = File::create_new(&tmp)?;
        let result = (|| {
            file.write_all(data)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub fn apply(request: &Request, approved: &Preview) -> Result<PathBuf> {
    apply_with_check(request, approved, steam::require_closed)
}

fn apply_with_check(
    request: &Request,
    approved: &Preview,
    require_closed: impl Fn() -> Result<()>,
) -> Result<PathBuf> {
    ensure!(!approved.changes.is_empty(), "Изменений нет");
    require_closed()?;
    check_account(&request.target)?;
    // Exclusive Windows handle, automatically removed on exit, including a crash.
    let _lock = File::options()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .custom_flags(0x04000000) // FILE_FLAG_DELETE_ON_CLOSE
        .open(request.target.dir.join("_transfer_570.lock"))
        .context(
            "Не удалось заблокировать папку получателя. Проверь права и другие окна переноса.",
        )?;
    ensure!(
        request.preview()? == *approved,
        "Файлы изменились. Открой предпросмотр заново."
    );
    let backup = snapshot(&request.target)
        .context("Не удалось создать полную копию. Настройки не изменены.")?;
    let root = request.target.dir.join("570");
    let mut written = 0;
    let result: Result<()> = (|| {
        require_closed()?;
        for change in &approved.changes {
            ensure!(
                read_config(&root, &change.path)? == change.before
                    && read_config(&backup, &change.path)? == change.before,
                "Настройки изменились во время копирования"
            );
            replace(&root.join(&change.path), change.after.as_deref())
                .with_context(|| change.path.display().to_string())?;
            written += 1;
            ensure!(
                read_config(&root, &change.path)? == change.after,
                "Ошибка проверки {}",
                change.path.display()
            );
        }
        Ok(())
    })();
    if let Err(e) = result {
        let mut failed = vec![];
        for change in approved.changes[..written].iter().rev() {
            if !matches!(read_config(&root, &change.path), Ok(data) if data == change.after)
                || replace(&root.join(&change.path), change.before.as_deref()).is_err()
                || !matches!(read_config(&root, &change.path), Ok(data) if data == change.before)
            {
                failed.push(change.path.display().to_string());
            }
        }
        if !failed.is_empty() {
            bail!(
                "{e:#}. Не удалось откатить: {}. Копия: {}",
                failed.join(", "),
                backup.display()
            );
        }
        bail!("{e:#}. Изменения отменены. Копия: {}", backup.display());
    }
    Ok(backup)
}

use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    fs, io,
    mem::size_of,
    path::{Path, PathBuf},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE, SYSTEMTIME},
    System::{Diagnostics::ToolHelp::*, SystemInformation::GetLocalTime},
};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
};

const STEAM_BASE: u64 = 76561197960265728;

#[derive(Clone, Debug)]
pub struct Account {
    pub id: u32,
    pub name: String,
    pub dir: PathBuf,
}

impl Account {
    pub fn display_name(&self) -> &str {
        if self.name.is_empty() {
            "Без ника"
        } else {
            &self.name
        }
    }

    pub fn label(&self) -> String {
        format!("{} · {}", self.display_name(), self.id)
    }

    pub fn steam_id(&self) -> u64 {
        STEAM_BASE + u64::from(self.id)
    }
}

pub fn locate() -> PathBuf {
    for (root, key, field) in [
        (HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Valve\Steam",
            "InstallPath",
        ),
    ] {
        if let Ok(path) = RegKey::predef(root)
            .open_subkey(key)
            .and_then(|k| k.get_value::<String, _>(field))
        {
            let path = PathBuf::from(display_path(&path));
            if path.join("userdata").is_dir() {
                return path;
            }
        }
    }
    PathBuf::from(r"C:\Program Files (x86)\Steam")
}

pub fn display_path(path: &str) -> String {
    let mut path = path.replace('/', "\\");
    if matches!(path.as_bytes(), [b'a'..=b'z', b':', ..]) {
        path[..1].make_ascii_uppercase();
    }
    path
}

#[test]
fn capitalizes_drive_letter_without_changing_folder_names() {
    assert_eq!(display_path("m:/Example/Steam"), r"M:\Example\Steam");
    assert_eq!(display_path(r"d:\Игры\steam"), r"D:\Игры\steam");
    assert_eq!(
        display_path(r"\\server\games\steam"),
        r"\\server\games\steam"
    );
}

fn personas(text: &str) -> Result<BTreeMap<u32, String>> {
    let doc = keyvalues_parser::parse(text.trim_start_matches('\u{feff}'))?;
    let users = doc
        .value
        .get_obj()
        .context("Неверный формат loginusers.vdf")?;
    let mut result = BTreeMap::new();
    for (key, values) in users.iter() {
        let Some(id) = key
            .parse::<u64>()
            .ok()
            .and_then(|id| id.checked_sub(STEAM_BASE))
            .and_then(|id| u32::try_from(id).ok())
        else {
            continue;
        };
        let name = values
            .first()
            .and_then(|v| v.get_obj())
            .and_then(|v| v.get("PersonaName"))
            .and_then(|v| v.first())
            .and_then(|v| v.get_str())
            .unwrap_or_default();
        result.insert(id, name.to_owned());
    }
    Ok(result)
}

pub fn accounts(root: &Path) -> Result<Vec<Account>> {
    ensure!(root.is_absolute(), "Укажи полный путь к папке Steam");
    let mut names = match fs::read_to_string(root.join("config/loginusers.vdf")) {
        Ok(text) => personas(&text).context("Не удалось прочитать ники Steam")?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => BTreeMap::new(),
        Err(e) => return Err(e).context("Не удалось открыть loginusers.vdf"),
    };
    let mut accounts = Vec::new();
    for entry in
        fs::read_dir(root.join("userdata")).context("Не удалось открыть Steam\\userdata")?
    {
        let entry = entry?;
        let Ok(id) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        if id == 0 || entry.file_name() != id.to_string().as_str() || !entry.file_type()?.is_dir() {
            continue;
        }
        if names.contains_key(&id) || entry.path().join("570").is_dir() {
            accounts.push(Account {
                id,
                name: names.remove(&id).unwrap_or_default(),
                dir: entry.path(),
            });
        }
    }
    accounts.sort_by_key(|a| (a.name.is_empty(), a.name.to_lowercase(), a.id));
    ensure!(
        !accounts.is_empty(),
        "В userdata нет локальных аккаунтов Dota 2"
    );
    Ok(accounts)
}

pub fn timestamp() -> String {
    let mut t = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut t) };
    format!(
        "{:04}{:02}{:02}_{:02}{:02}{:02}_{:03}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
    )
}

/// Steam can retain the old file size in memory and truncate reads after a transfer.
pub fn require_closed() -> Result<()> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error()).context("Не удалось проверить процессы");
    }
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut found = unsafe { Process32FirstW(snapshot, &mut entry) };
    while found != 0 {
        let len = entry
            .szExeFile
            .iter()
            .position(|&x| x == 0)
            .unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
        if name.eq_ignore_ascii_case("dota2.exe") || name.eq_ignore_ascii_case("steam.exe") {
            break;
        }
        found = unsafe { Process32NextW(snapshot, &mut entry) };
    }
    let error = io::Error::last_os_error();
    unsafe { CloseHandle(snapshot) };
    ensure!(
        found == 0,
        "Закройте Dota 2 и полностью выйдите из Steam (Steam → Выход). Иначе игра может прочитать только часть файла сеток."
    );
    if error.raw_os_error() != Some(ERROR_NO_MORE_FILES as i32) {
        return Err(error).context("Не удалось проверить процессы");
    }
    Ok(())
}

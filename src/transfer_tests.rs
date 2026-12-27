use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let parent = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
        fs::create_dir_all(&parent).unwrap();
        let dir = parent.join(format!(
            "fixture-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn request(&self) -> Request {
        let account = |id: u32, name: &str| {
            let dir = self.0.join("userdata").join(id.to_string());
            fs::create_dir_all(&dir).unwrap();
            Account {
                id,
                dir,
                name: name.into(),
            }
        };
        Request {
            source: account(1, "Source"),
            target: account(2, "Steam Persona"),
            selected: ALL,
            backup: None,
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn write(path: &Path, data: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap();
}

fn apply_fixture(request: &Request, approved: &Preview) -> Result<PathBuf> {
    apply_with_check(request, approved, || Ok(()))
}

#[test]
fn transfer_and_restore_keep_nick_and_unrelated_files() {
    let fixture = Fixture::new();
    let mut request = fixture.request();
    let source = request.source.dir.join("570");
    let target = request.target.dir.join("570");
    let guide = "remote/guides/test.build";
    let grid = "remote/cfg/hero_grid_config.json";
    let chat = "remote/cfg/chat.cfg";
    let source_convars = b"\"cfg\"\r\n{\r\n\t\"name\"\t\t\"Source\"\r\n\t\"key\"\t\"new\"\r\n}\r\n";
    let target_convars = "\"cfg\"\n{\n\t\"name\"\t\"Ник $1 \\\"♥\\\"\"\n}\n";
    let expected_convars =
        "\"cfg\"\r\n{\r\n\t\"name\"\t\t\"Ник $1 \\\"♥\\\"\"\r\n\t\"key\"\t\"new\"\r\n}\r\n";
    write(&source.join(CONVARS[0]), source_convars);
    write(&target.join(CONVARS[0]), target_convars.as_bytes());
    write(&source.join(guide), b"guide");
    write(&source.join(grid), b"source grid");
    write(&target.join(grid), b"target grid");
    write(&source.join(chat), b"VBKV\0\xff");
    File::options()
        .write(true)
        .open(source.join(chat))
        .unwrap()
        .set_modified(UNIX_EPOCH)
        .unwrap();
    for path in [
        "remotecache.vdf",
        "remote/cfg/stats.dat",
        "local/cfg/machine_convars.vcfg",
    ] {
        write(&source.join(path), b"do not copy");
        write(&target.join(path), b"original");
    }
    request.selected[2] = false;
    let preview = request.preview().unwrap();
    assert_eq!(preview.changes.len(), 3);
    assert_eq!(preview.counts(), (2, 1, 0));
    let backup = apply_fixture(&request, &preview).unwrap();
    assert_eq!(
        fs::read(target.join(CONVARS[0])).unwrap(),
        expected_convars.as_bytes()
    );
    assert_eq!(fs::read(target.join(chat)).unwrap(), b"VBKV\0\xff");
    assert!(fs::metadata(target.join(chat)).unwrap().modified().unwrap() > UNIX_EPOCH);
    assert_eq!(fs::read(target.join(guide)).unwrap(), b"guide");
    assert_eq!(fs::read(target.join(grid)).unwrap(), b"target grid");
    assert_eq!(
        fs::read(backup.join("remotecache.vdf")).unwrap(),
        b"original"
    );
    assert_eq!(
        fs::read(target.join("remotecache.vdf")).unwrap(),
        b"original"
    );
    assert_eq!(
        fs::read(target.join("local/cfg/machine_convars.vcfg")).unwrap(),
        b"original"
    );
    assert_eq!(fs::read(source.join(CONVARS[0])).unwrap(), source_convars);

    write(&target.join("remote/cfg/stats.dat"), b"new game stats");
    request.backup = backups(&request.target)
        .unwrap()
        .into_iter()
        .find(|entry| entry.path == backup);
    assert!(request.backup.is_some());
    let restore = request.preview().unwrap();
    assert_eq!(
        restore.changes.iter().filter(|x| x.after.is_none()).count(),
        2
    );
    assert_eq!(restore.counts(), (0, 1, 2));
    apply_fixture(&request, &restore).unwrap();
    assert_eq!(
        fs::read(target.join(CONVARS[0])).unwrap(),
        target_convars.as_bytes()
    );
    assert_eq!(
        fs::read(target.join("remote/cfg/stats.dat")).unwrap(),
        b"new game stats"
    );
    assert!(!target.join(chat).exists());
    assert!(!target.join(guide).exists());
}

#[test]
fn selected_categories_round_trip_with_verified_backup() {
    let fixture = Fixture::new();
    let mut request = fixture.request();
    request.selected.fill(false);
    for group in [0, 1, 2, 7] {
        request.selected[group] = true;
    }
    let source = request.source.dir.join("570");
    let target = request.target.dir.join("570");
    let original_convars = b"\"cfg\"\n{\n\t\"name\"\t\"Target\"\n\t\"key\"\t\"old\"\n}\n";
    let source_convars = b"\"cfg\"\n{\n\t\"name\"\t\"Source\"\n\t\"key\"\t\"new\"\n}\n";
    let transferred_convars = b"\"cfg\"\n{\n\t\"name\"\t\"Target\"\n\t\"key\"\t\"new\"\n}\n";
    let original_grid = br#"{"version":3,"configs":[]}"#;
    let source_grid = br#"{"version":3,"configs":[{"config_name":"Source","categories":[]}]}"#;
    let replaced: [(&str, &[u8], &[u8]); 4] = [
        (CONVARS[0], original_convars, source_convars),
        ("remote/user_keys.vcfg", b"old binds", b"new binds"),
        ("local/cfg/video.txt", b"old video", b"new video"),
        (HERO_GRID, original_grid, source_grid),
    ];
    for (path, before, from) in replaced {
        write(&target.join(path), before);
        write(&source.join(path), from);
    }
    let new_bind = "local/cfg/user_keys_0_slot0.vcfg";
    write(&source.join(new_bind), b"local binds");

    let preview = request.preview().unwrap();
    assert_eq!(preview.counts(), (1, 4, 0));
    assert_eq!(preview.hero_grids, Some(1));
    let backup = apply_fixture(&request, &preview).unwrap();
    for (path, before, from) in replaced {
        let expected = if path == CONVARS[0] {
            transferred_convars.as_slice()
        } else {
            from
        };
        assert_eq!(fs::read(target.join(path)).unwrap(), expected, "{path}");
        assert_eq!(fs::read(backup.join(path)).unwrap(), before, "{path}");
    }
    assert_eq!(fs::read(target.join(new_bind)).unwrap(), b"local binds");

    let copy = backups(&request.target).unwrap().remove(0);
    assert_eq!(copy.path, backup);
    assert!(!copy.legacy);
    request.backup = Some(copy);
    let restore = request.preview().unwrap();
    assert_eq!(restore.counts(), (0, 4, 1));
    assert_eq!(restore.hero_grids, Some(0));
    apply_fixture(&request, &restore).unwrap();
    for (path, before, _) in replaced {
        assert_eq!(fs::read(target.join(path)).unwrap(), before, "{path}");
    }
    assert!(!target.join(new_bind).try_exists().unwrap());
}

#[test]
fn stale_preview_and_failed_replace_leave_destination_unchanged() {
    let fixture = Fixture::new();
    let request = fixture.request();
    let source = request.source.dir.join("570");
    let target = request.target.dir.join("570");
    let first = "local/cfg/video.txt";
    let second = "remote/cfg/chat.cfg";
    for path in [first, second] {
        write(&source.join(path), b"after");
        write(&target.join(path), b"before");
    }
    let preview = request.preview().unwrap();
    write(&target.join(first), b"edited since preview");
    let error = apply_fixture(&request, &preview).unwrap_err();
    assert!(
        error.to_string().contains("предпросмотр заново"),
        "{error:#}"
    );
    assert!(backups(&request.target).unwrap().is_empty());

    let preview = request.preview().unwrap();
    // Let backup and verification read the file, but block replacement on Windows.
    let held = File::options()
        .read(true)
        .share_mode(1)
        .open(target.join(second))
        .unwrap();
    let error = apply_fixture(&request, &preview).unwrap_err();
    assert!(
        error.to_string().contains("Изменения отменены"),
        "{error:#}"
    );
    assert_eq!(
        fs::read(target.join(first)).unwrap(),
        b"edited since preview"
    );
    drop(held);
    assert_eq!(fs::read(target.join(second)).unwrap(), b"before");
}

#[test]
fn larger_grid_replaces_old_file_and_is_recognized_on_retry() {
    let fixture = Fixture::new();
    let mut request = fixture.request();
    request.selected.fill(false);
    request.selected[2] = true;
    let source = request.source.dir.join("570").join(HERO_GRID);
    let target = request.target.dir.join("570").join(HERO_GRID);
    let grid = |count: usize, size: usize| {
        let configs = (0..count)
            .map(|i| {
                serde_json::json!({
                    "config_name": format!("Сетка {i}"), "categories": []
                })
            })
            .collect::<Vec<_>>();
        let mut bytes =
            serde_json::to_vec(&serde_json::json!({"version":3,"configs":configs})).unwrap();
        bytes.splice(1..1, std::iter::repeat_n(b' ', size - bytes.len()));
        bytes
    };
    let large = grid(18, 167_352);
    let small = grid(3, 5_034);
    write(&target, &small);
    write(&source, &large[..small.len()]);
    assert!(request.preview().is_err());
    assert_eq!(fs::read(&target).unwrap(), small);
    write(&source, &large);
    let preview = request.preview().unwrap();
    assert_eq!(preview.hero_grids, Some(18));
    assert!(!preview.grid_unchanged());
    assert_eq!(preview.counts(), (0, 1, 0));
    let backup = apply_fixture(&request, &preview).unwrap();
    assert_eq!(fs::read(backup.join(HERO_GRID)).unwrap(), small);
    assert_eq!(fs::read(&target).unwrap(), large);
    let retry = request.preview().unwrap();
    assert_eq!(retry.hero_grids, Some(18));
    assert!(retry.grid_unchanged());
    assert_eq!(retry.same, 1);
    assert!(retry.changes.is_empty());
}

#[test]
fn same_account_is_rejected_by_steam_id() {
    let fixture = Fixture::new();
    let mut request = fixture.request();
    request.target.id = request.source.id;
    let error = request.preview().unwrap_err();
    assert!(error.to_string().contains("Выбери два разных аккаунта"));
}

#[test]
fn legacy_backups_are_listed_and_restored() {
    let fixture = Fixture::new();
    let mut request = fixture.request();
    let legacy = request.target.dir.join("_backup_570_20261201");
    let target = request.target.dir.join("570");
    write(&legacy.join("local/cfg/video.txt"), b"original video");
    write(&legacy.join("remotecache.vdf"), b"old Steam metadata");
    write(&target.join("local/cfg/video.txt"), b"current video");
    write(&target.join("remote/user_keys.vcfg"), b"current keys");
    write(
        &target.join("remote/guides/current.build"),
        b"current guide",
    );
    write(&target.join("remotecache.vdf"), b"current Steam metadata");
    let copies = backups(&request.target).unwrap();
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].date, "01.12.2026");
    request.backup = Some(copies[0].clone());
    let preview = request.preview().unwrap();
    assert_eq!(preview.counts(), (0, 1, 0));
    apply_fixture(&request, &preview).unwrap();
    assert_eq!(
        fs::read(target.join("remote/user_keys.vcfg")).unwrap(),
        b"current keys"
    );
    assert_eq!(
        fs::read(target.join("remote/guides/current.build")).unwrap(),
        b"current guide"
    );
    assert_eq!(
        fs::read(target.join("local/cfg/video.txt")).unwrap(),
        b"original video"
    );
    assert_eq!(
        fs::read(target.join("remotecache.vdf")).unwrap(),
        b"current Steam metadata"
    );
}

#[test]
fn empty_legacy_marker_never_authorizes_deletion() {
    let fixture = Fixture::new();
    let mut request = fixture.request();
    let old = request.target.dir.join("_backup_570_20261201_121212_123");
    write(&old.join(BACKUP_MARKER), b"");
    write(
        &request.target.dir.join("570/remote/user_keys.vcfg"),
        b"keys",
    );
    request.backup = Some(backups(&request.target).unwrap().remove(0));
    assert!(request.preview().unwrap().changes.is_empty());
}

#[test]
fn verified_backup_cannot_be_restored_to_another_account() {
    let fixture = Fixture::new();
    let mut request = fixture.request();
    write(
        &request.source.dir.join("570/local/cfg/video.txt"),
        b"foreign",
    );
    let backup = snapshot(&request.source).unwrap();
    fs::rename(
        &backup,
        request.target.dir.join(backup.file_name().unwrap()),
    )
    .unwrap();
    request.backup = Some(backups(&request.target).unwrap().remove(0));
    assert!(
        request
            .preview()
            .unwrap_err()
            .to_string()
            .contains("другому аккаунту")
    );
}

#[test]
fn damaged_backup_blocks_preview_and_recheck_before_writing() {
    let fixture = Fixture::new();
    let mut request = fixture.request();
    let video = "local/cfg/video.txt";
    let live = request.target.dir.join("570").join(video);
    write(&live, b"old");
    let backup = snapshot(&request.target).unwrap();
    request.backup = Some(backups(&request.target).unwrap().remove(0));
    write(&live, b"new");
    let approved = request.preview().unwrap();
    assert_eq!(approved.counts(), (0, 1, 0));

    write(&backup.join(video), b"bad");
    assert!(request.preview().is_err());
    assert!(apply_fixture(&request, &approved).is_err());
    assert_eq!(backups(&request.target).unwrap().len(), 1);
    assert_eq!(fs::read(live).unwrap(), b"new");
    fs::remove_file(backup.join(video)).unwrap();
    assert!(request.preview().is_err());
    write(&backup.join(video), b"old");
    write(&backup.join("remote/guides/extra.build"), b"extra");
    assert!(request.preview().is_err());
    fs::remove_file(backup.join("remote/guides/extra.build")).unwrap();
    assert_eq!(request.preview().unwrap(), approved);
    fs::remove_file(backup.join(BACKUP_MARKER)).unwrap();
    assert!(request.preview().is_err());
}

#[test]
fn game_starting_during_backup_blocks_write() {
    let fixture = Fixture::new();
    let request = fixture.request();
    let file = "570/local/cfg/video.txt";
    write(&request.source.dir.join(file), b"new");
    write(&request.target.dir.join(file), b"old");
    let preview = request.preview().unwrap();
    let checks = std::cell::Cell::new(0);
    let result = apply_with_check(&request, &preview, || {
        checks.set(checks.get() + 1);
        ensure!(checks.get() == 1, "game started");
        Ok(())
    });
    assert!(result.unwrap_err().to_string().contains("game started"));
    assert_eq!(checks.get(), 2);
    assert_eq!(fs::read(request.target.dir.join(file)).unwrap(), b"old");
}

#[test]
#[ignore = "requires Steam or Dota 2 to be running"]
fn running_client_blocks_real_apply_before_backup() {
    let fixture = Fixture::new();
    let request = fixture.request();
    write(
        &request
            .source
            .dir
            .join("570/remote/cfg/hero_grid_config.json"),
        br#"{"version":3,"configs":[]}"#,
    );
    let err = apply(&request, &request.preview().unwrap()).unwrap_err();
    assert!(err.to_string().contains("Steam → Выход"));
    assert!(backups(&request.target).unwrap().is_empty());
    assert!(!request.target.dir.join("570").exists());
}

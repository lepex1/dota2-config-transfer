use eframe::egui::ColorImage;
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
    time::Duration,
};
use ureq::{
    Agent,
    tls::{TlsConfig, TlsProvider},
};

const MAX_RESPONSE: u64 = 1024 * 1024;

pub fn agent() -> Agent {
    let config = Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(5)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .build(),
        )
        .build();
    Agent::new_with_config(config)
}

fn download(agent: &Agent, url: &str) -> Option<Vec<u8>> {
    let mut response = agent.get(url).call().ok()?;
    if !response.status().is_success() {
        return None;
    }
    read_limited(response.body_mut().as_reader())
}

fn read_limited(reader: impl Read) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(MAX_RESPONSE + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_RESPONSE).then_some(bytes)
}

pub fn cached(root: &Path, steam_id: u64) -> Option<ColorImage> {
    let path = root
        .join("config/avatarcache")
        .join(format!("{steam_id}.png"));
    decode(read_limited(File::open(path).ok()?)?)
}

fn cdn_url(profile: &str) -> Option<&str> {
    let (_, tag) = profile.split_once("<avatarIcon>")?;
    let (tag, _) = tag.split_once("</avatarIcon>")?;
    let tag = tag.trim();
    let url = match tag.strip_prefix("<![CDATA[") {
        Some(cdata) => cdata.strip_suffix("]]>")?.trim(),
        None => tag,
    };
    let (host, file) = url.strip_prefix("https://")?.split_once('/')?;
    let hash = file.strip_suffix(".jpg")?;
    // The profile is external data; only Steam's known CDN hosts may receive a request.
    (matches!(
        host,
        "avatars.fastly.steamstatic.com"
            | "avatars.akamai.steamstatic.com"
            | "avatars.steamstatic.com"
    ) && hash.len() == 40
        && hash.bytes().all(|c| c.is_ascii_hexdigit()))
    .then_some(url)
}

pub fn fetch(agent: &Agent, steam_id: u64) -> Option<ColorImage> {
    let profile = download(
        agent,
        &format!("https://steamcommunity.com/profiles/{steam_id}/?xml=1"),
    )?;
    let url = cdn_url(std::str::from_utf8(&profile).ok()?)?;
    decode(download(agent, url)?)
}

fn decode(bytes: Vec<u8>) -> Option<ColorImage> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(512);
    limits.max_image_height = Some(512);
    limits.max_alloc = Some(8 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?.thumbnail_exact(32, 32).into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([32, 32], image.as_raw()))
}

#[test]
fn accepts_only_steam_avatar_urls() {
    let hash = "0123456789abcdef0123456789abcdef01234567";
    let tag =
        |host, file| format!("<avatarIcon><![CDATA[https://{host}/{file}.jpg]]></avatarIcon>");
    let cdn = "avatars.fastly.steamstatic.com";
    assert!(cdn_url(&tag(cdn, hash)).is_some());
    assert!(
        cdn_url(&format!(
            "<avatarIcon>https://{cdn}/{hash}.jpg</avatarIcon>"
        ))
        .is_some()
    );
    assert!(cdn_url(&tag("avatars.fastly.steamstatic.com.example.org", hash)).is_none());
    assert!(cdn_url(&tag(cdn, "../private")).is_none());
}

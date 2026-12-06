use std::{
    borrow::Cow,
    collections::HashMap,
    io::Read,
    path::{Path, PathBuf},
};

use brie_cfg::Brie;
use brie_download::{download_file, mp, ureq};
use image::{GenericImageView, ImageFormat};
use indicatif::{ProgressBar, ProgressFinish, ProgressStyle};
use log::{debug, error, info, warn};
use rayon::iter::{IntoParallelIterator, IntoParallelRefIterator, ParallelIterator};
use serde::{Deserialize, Serialize};

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("Download error. {0}")]
    Download(#[from] brie_download::Error),
    #[error("HTTP error. {0}")]
    Http(#[from] Box<ureq::Error>),
    #[error("IO error. {0}")]
    Io(#[from] std::io::Error),
    #[error("URL error. {0}")]
    Url(#[from] url::ParseError),
    #[error("Invalid URL.")]
    InvalidUrl,
    #[error("Image error. {0}")]
    Image(#[from] image::ImageError),
    #[error("PNG error. {0}")]
    Png(#[from] png::EncodingError),
    #[error("JSON error. {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Deserialize)]
struct Container<T> {
    data: T,
}

#[derive(Deserialize)]
struct AutocompleteResponse {
    id: u32,
}

/// Where the `SteamGridDB` API is.
const API_URL: &str = "https://www.steamgriddb.com/api/v2";

/// The `SteamGridDB` API at `api_url` (without a trailing slash), used with `token`.
#[derive(Clone, Copy)]
struct SteamGridDb<'a> {
    api_url: &'a str,
    token: &'a str,
}

fn autocomplete(api: SteamGridDb<'_>, name: &str) -> Result<Option<u32>, Error> {
    info!("Finding steamgriddb id for `{name}`");

    let mut url = url::Url::parse(&format!("{}/search/autocomplete", api.api_url))?;
    url.path_segments_mut()
        .map_err(|()| Error::InvalidUrl)?
        .push(name);

    let res: Container<Vec<AutocompleteResponse>> = ureq()
        .get(url.as_str())
        .header("Authorization", format!("Bearer {}", api.token))
        .call()
        .map_err(Box::new)?
        .body_mut()
        .read_json()
        .map_err(Box::new)?;

    Ok(res.data.first().map(|r| r.id))
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ImageKind {
    Grid,
    Icon,
    Hero,
    Logo,
}

impl ImageKind {
    pub fn all() -> [ImageKind; 4] {
        [
            ImageKind::Grid,
            ImageKind::Icon,
            ImageKind::Hero,
            ImageKind::Logo,
        ]
    }

    fn path(self) -> &'static str {
        match self {
            ImageKind::Grid => "grids",
            ImageKind::Icon => "icons",
            ImageKind::Hero => "heroes",
            ImageKind::Logo => "logos",
        }
    }

    fn require_png(self) -> bool {
        matches!(self, Self::Grid | Self::Icon)
    }
}

impl std::fmt::Display for ImageKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ImageKind::Grid => "grid",
            ImageKind::Icon => "icon",
            ImageKind::Hero => "hero",
            ImageKind::Logo => "logo",
        })
    }
}

impl ImageKind {
    fn filter(self, images: &[ImageResponse]) -> Option<&str> {
        match self {
            ImageKind::Grid => images
                .iter()
                .find(|img| img.width == 600)
                .or(images.first())
                .map(|img| img.url.as_str()),
            ImageKind::Icon | ImageKind::Hero | ImageKind::Logo => {
                images.first().map(|img| img.thumb.as_str())
            }
        }
    }
}

#[derive(Deserialize)]
struct ImageResponse {
    url: String,
    thumb: String,
    width: u32,
}

fn image(
    api: SteamGridDb<'_>,
    kind: ImageKind,
    id: u32,
    name: &str,
) -> Result<Option<Vec<u8>>, Error> {
    info!("Downloading and re-encoding `{kind}` image for {id} ({name})");

    let url = format!(
        "{api_url}/{kind}/game/{id}",
        api_url = api.api_url,
        kind = kind.path()
    );

    let res: Container<Vec<ImageResponse>> = ureq()
        .get(&url)
        .header("Authorization", format!("Bearer {}", api.token))
        .call()
        .map_err(Box::new)?
        .body_mut()
        .read_json()
        .map_err(Box::new)?;

    let Some(url) = kind.filter(&res.data) else {
        return Ok(None);
    };

    let (mut lib, pb) = download_file(url, None)?.progress(format!("{id}-{kind}"));

    let mut img = Vec::new();
    lib.read_to_end(&mut img)?;
    pb.finish();

    if kind.require_png() {
        let pb = mp().add(
            ProgressBar::new_spinner()
                .with_message(format!("Converting {id}-{kind} ({name}) to png"))
                .with_finish(ProgressFinish::AndLeave)
                .with_style(
                    ProgressStyle::with_template("{spinner:.green} [{elapsed_precise}] {msg:>15}")
                        .unwrap(),
                ),
        );
        img = convert_to_png(&img)?;
        pb.finish_with_message(format!("Converted {id}-{kind} to png"));
    }

    Ok(Some(img))
}

fn convert_to_png(image: &[u8]) -> Result<Vec<u8>, Error> {
    let image = image::load_from_memory(image)?;
    let (width, height) = image.dimensions();

    let (color_type, image) = match &image {
        image::DynamicImage::ImageLuma8(_) | image::DynamicImage::ImageLuma16(_) => {
            (png::ColorType::Grayscale, image.into_luma8().into_vec())
        }
        image::DynamicImage::ImageLumaA8(_) | image::DynamicImage::ImageLumaA16(_) => (
            png::ColorType::GrayscaleAlpha,
            image.into_luma_alpha8().into_vec(),
        ),
        image::DynamicImage::ImageRgb8(_)
        | image::DynamicImage::ImageRgb16(_)
        | image::DynamicImage::ImageRgb32F(_) => {
            (png::ColorType::Rgb, image.into_rgb8().into_vec())
        }
        _ => (png::ColorType::Rgba, image.into_rgba8().into_vec()),
    };

    let mut png: Vec<u8> = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(color_type);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::default());
    encoder.set_filter(png::Filter::NoFilter);

    let mut writer = encoder.write_header()?;
    writer.write_image_data(&image)?;
    drop(writer);

    Ok(png)
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
pub struct Images(HashMap<ImageKind, PathBuf>);

impl Images {
    pub fn get(&self, kind: ImageKind) -> Option<&Path> {
        self.0.get(&kind).map(PathBuf::as_path)
    }
}

#[derive(Default, Serialize, Deserialize)]
struct CachedAssets {
    ids: HashMap<String, Option<u32>>,
    images: HashMap<u32, Images>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Assets {
    ids: HashMap<String, u32>,
    images: HashMap<u32, Images>,
}

impl Assets {
    pub fn get_all(&self, name: &str) -> Cow<'_, Images> {
        let Some(id) = self.ids.get(name) else {
            return Cow::Owned(Images::default());
        };

        match self.images.get(id) {
            Some(images) => Cow::Borrowed(images),
            None => Cow::Owned(Images::default()),
        }
    }

    pub fn get(&self, name: &str, kind: ImageKind) -> Option<&Path> {
        let id = self.ids.get(name)?;

        self.images
            .get(id)
            .and_then(|i| i.0.get(&kind))
            .map(PathBuf::as_path)
    }
}

fn ensure_steamgriddb_ids(
    assets: &mut CachedAssets,
    api: SteamGridDb<'_>,
    config: &Brie,
) -> HashMap<String, u32> {
    info!("Finding missing steamgriddb ids");

    // Find ids in steamgriddb for units missing it. Ideally it should append it to `brie.yaml`, but
    // that might be complicated, considering formatting and comments should remain intact.
    let found_ids = config
        .units
        .par_iter()
        .map(|(k, v)| (k, v.common()))
        .filter(|(k, v)| !assets.ids.contains_key(*k) && v.steamgriddb_id.is_none())
        .filter_map(
            |(k, v)| match autocomplete(api, v.name.as_ref().unwrap_or(k)) {
                Ok(Some(id)) => Some((k, Some(id))),
                Ok(None) => {
                    warn!("No id found for unit {k} in steamgriddb");
                    Some((k, None))
                }
                Err(e) => {
                    error!("Failed to find id for {k}: {e}");
                    None
                }
            },
        )
        .map(|(k, id)| (k.to_owned(), id))
        .collect::<HashMap<_, _>>();

    if !found_ids.is_empty() {
        debug!("Found ids: {found_ids:?}");
        assets.ids.extend(found_ids);
    }

    // Merge cached ids with ids defined in the unit file
    let cached_ids = assets
        .ids
        .iter()
        .filter_map(|(k, v)| v.map(|v| (k.clone(), v)));

    let mut predefined_ids = config
        .units
        .iter()
        .map(|(k, v)| (k, v.common()))
        .filter_map(|(k, v)| v.steamgriddb_id.map(|id| (k.to_owned(), id)))
        .collect::<HashMap<_, _>>();

    predefined_ids.extend(cached_ids);
    predefined_ids
}

fn ensure_images_exist(
    assets: &mut CachedAssets,
    id_map: &HashMap<String, u32>,
    api: SteamGridDb<'_>,
    cache_dir: &Path,
) {
    let _ = std::fs::create_dir_all(cache_dir.join("images"));

    let ids = id_map
        .iter()
        .map(|(name, id)| (id, (name, assets.images.get(id))))
        .collect::<HashMap<_, _>>();
    let paths = ids
        .par_iter()
        .flat_map(|(&&id, &name)| ImageKind::all().map(|kind| (id, name, kind)))
        .into_par_iter()
        .filter_map(|(id, (name, cache), kind)| {
            if let Some(cached) = cache.and_then(|c| c.0.get(&kind)) {
                if cached.exists() {
                    return Some(((id, kind), cached.clone()));
                }
            }

            let path = cache_dir.join("images").join(format!("{id}-{kind}"));
            match image(api, kind, id, name) {
                Ok(Some(img)) => {
                    let ext = match image::guess_format(&img) {
                        Ok(ImageFormat::Jpeg) => "jpg",
                        Ok(ImageFormat::Png) => "png",
                        // TODO: handle this case
                        format => {
                            warn!("Unknown image format: {format:?}");
                            "png"
                        }
                    };

                    let path = path.with_extension(ext);

                    // TODO: error handling?
                    let _ = std::fs::write(&path, img);
                    Some(((id, kind), path))
                }
                Ok(None) => {
                    warn!("No `{kind}` image found for id {id} ({name})");
                    None
                }
                Err(e) => {
                    error!("Failed to download `{kind}` image for id {id} ({name}): {e}");
                    None
                }
            }
        })
        .collect::<HashMap<_, _>>();

    for ((id, kind), path) in paths {
        assets.images.entry(id).or_default().0.insert(kind, path);
    }
}

pub fn download_all(cache_dir: &Path, config: &Brie) -> Result<Assets, Error> {
    download_all_from(API_URL, cache_dir, config)
}

fn download_all_from(api_url: &str, cache_dir: &Path, config: &Brie) -> Result<Assets, Error> {
    info!("Downloading banners and icons from steamgriddb");
    let _ = std::fs::create_dir_all(cache_dir);

    let asset_cache = cache_dir.join("assets.json");
    let mut assets: CachedAssets = std::fs::read(&asset_cache)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();

    let Some(token) = config.tokens.as_ref().and_then(|t| t.steamgriddb.as_ref()) else {
        warn!("steamgriddb_token is not defined in the config");
        return Ok(Assets {
            ids: assets
                .ids
                .into_iter()
                .filter_map(|(k, v)| v.map(|v| (k, v)))
                .collect(),
            images: assets.images,
        });
    };

    let api = SteamGridDb { api_url, token };
    let id_map = ensure_steamgriddb_ids(&mut assets, api, config);
    ensure_images_exist(&mut assets, &id_map, api, cache_dir);

    let cached_ids = serde_json::to_vec(&assets)?;
    std::fs::write(&asset_cache, cached_ids)?;

    Ok(Assets {
        ids: id_map,
        images: assets.images,
    })
}
#[cfg(test)]
mod tests {
    use std::{io::Cursor, path::PathBuf};

    use brie_cfg::Tokens;
    use image::{DynamicImage, ImageFormat, RgbImage};
    use mockito::{Matcher, Mock, Server, ServerGuard};

    use super::{autocomplete, download_all_from, image, Error, ImageKind, SteamGridDb};

    const TOKEN: &str = "token";

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/steamgriddb");

    /// A fixture, with the image URLs in it pointing at `server`.
    fn fixture(server: &ServerGuard, name: &str) -> String {
        std::fs::read_to_string(format!("{FIXTURES}/{name}"))
            .unwrap()
            .replace("{server}", &server.url())
    }

    fn encoded(format: ImageFormat) -> Vec<u8> {
        let mut bytes = Vec::new();
        DynamicImage::ImageRgb8(RgbImage::new(2, 3))
            .write_to(&mut Cursor::new(&mut bytes), format)
            .unwrap();
        bytes
    }

    /// A mock of an API call, to be `create`d.
    fn api_get(server: &mut ServerGuard, path: &str, body: &str) -> Mock {
        server
            .mock("GET", path)
            .match_header("Authorization", format!("Bearer {TOKEN}").as_str())
            .with_body(body)
    }

    /// Serves the images of `grids.json` and `icons.json`, and no heroes and logos for game 4265:
    /// those are expected to be asked for in each of `runs`.
    fn images(server: &mut ServerGuard, runs: usize) -> Vec<Mock> {
        let grids = fixture(server, "grids.json");
        let icons = fixture(server, "icons.json");
        vec![
            api_get(server, "/grids/game/4265", &grids).create(),
            api_get(server, "/icons/game/4265", &icons).create(),
            api_get(server, "/heroes/game/4265", r#"{"data":[]}"#)
                .expect(runs)
                .create(),
            api_get(server, "/logos/game/4265", r#"{"data":[]}"#)
                .expect(runs)
                .create(),
            // The 600 pixels wide grid, as a JPEG to be converted.
            server
                .mock("GET", "/grid/4904f82c12cecf6ec070fe77d7e913ce.png")
                .with_body(encoded(ImageFormat::Jpeg))
                .create(),
            server
                .mock("GET", "/grid/aa5e3e8ba7df0128c51ba66783119d40.png")
                .expect(0)
                .create(),
            // Icons are taken from the thumbnail.
            server
                .mock("GET", "/icon_thumb/b9a8f4af85454f7c56c06f0a39e7ec23.png")
                .with_body(encoded(ImageFormat::Png))
                .create(),
        ]
    }

    #[test]
    fn autocomplete_takes_the_first_match() {
        let mut server = Server::new();
        let body = fixture(&server, "autocomplete.json");
        let found = api_get(&mut server, "/search/autocomplete/The%20Witcher%203", &body).create();
        let none = api_get(
            &mut server,
            "/search/autocomplete/Nothing",
            r#"{"success":true,"data":[]}"#,
        )
        .create();

        let url = server.url();
        let api = SteamGridDb {
            api_url: &url,
            token: TOKEN,
        };
        assert_eq!(autocomplete(api, "The Witcher 3").unwrap(), Some(4265));
        assert_eq!(autocomplete(api, "Nothing").unwrap(), None);

        found.assert();
        none.assert();
    }

    #[test]
    fn autocomplete_http_error() {
        let mut server = Server::new();
        server
            .mock("GET", Matcher::Any)
            .with_status(401)
            .with_body(r#"{"success":false,"errors":["Unauthorized"]}"#)
            .create();

        let url = server.url();
        let api = SteamGridDb {
            api_url: &url,
            token: TOKEN,
        };
        let err = autocomplete(api, "The Witcher 3").unwrap_err();
        assert!(matches!(err, Error::Http(_)), "{err:?}");
    }

    #[test]
    fn images_are_selected_and_converted() {
        let mut server = Server::new();
        let mocks = images(&mut server, 1);

        let url = server.url();
        let api = SteamGridDb {
            api_url: &url,
            token: TOKEN,
        };

        let grid = image(api, ImageKind::Grid, 4265, "game").unwrap().unwrap();
        assert_eq!(image::guess_format(&grid).unwrap(), ImageFormat::Png);
        let icon = image(api, ImageKind::Icon, 4265, "game").unwrap().unwrap();
        assert_eq!(image::guess_format(&icon).unwrap(), ImageFormat::Png);
        assert!(image(api, ImageKind::Hero, 4265, "game").unwrap().is_none());
        assert!(image(api, ImageKind::Logo, 4265, "game").unwrap().is_none());

        for mock in mocks {
            mock.assert();
        }
    }

    struct TestDir(PathBuf);

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn download_all_finds_ids_and_caches_images() {
        let mut server = Server::new();
        let body = fixture(&server, "autocomplete.json");
        let witcher =
            api_get(&mut server, "/search/autocomplete/The%20Witcher%203", &body).create();
        let unknown = api_get(
            &mut server,
            "/search/autocomplete/unknown",
            r#"{"success":true,"data":[]}"#,
        )
        .create();
        let images = images(&mut server, 2);

        let cache_dir = TestDir(
            std::env::temp_dir().join(format!("briectl-assets-test-{}", std::process::id())),
        );
        let config = brie_cfg::Brie {
            tokens: Some(Tokens {
                steamgriddb: Some(TOKEN.to_owned()),
                github: None,
            }),
            units: [
                (
                    "witcher3".to_owned(),
                    brie_cfg::Unit::Native(brie_cfg::NativeUnit {
                        common: brie_cfg::UnitCommon {
                            name: Some("The Witcher 3".to_owned()),
                            ..Default::default()
                        },
                    }),
                ),
                (
                    "unknown".to_owned(),
                    brie_cfg::Unit::Wine(brie_cfg::WineUnit::default()),
                ),
            ]
            .into(),
            paths: brie_cfg::Paths::default(),
        };

        let url = server.url();
        let assets = download_all_from(&url, &cache_dir.0, &config).unwrap();

        assert!(assets.get("unknown", ImageKind::Grid).is_none());
        let grid = assets.get("witcher3", ImageKind::Grid).unwrap();
        assert_eq!(grid, cache_dir.0.join("images").join("4265-grid.png"));
        assert!(grid.exists());
        assert!(assets.get("witcher3", ImageKind::Icon).unwrap().exists());
        assert!(assets.get("witcher3", ImageKind::Hero).is_none());
        assert!(cache_dir.0.join("assets.json").exists());

        // Found ids and downloaded images are cached: a second run asks only for the images that
        // were missing.
        let again = download_all_from(&url, &cache_dir.0, &config).unwrap();
        assert_eq!(again.get("witcher3", ImageKind::Grid), Some(grid));

        witcher.assert();
        unknown.assert();
        for mock in images {
            mock.assert();
        }
    }
}

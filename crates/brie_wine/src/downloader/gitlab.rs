use brie_download::ureq;
use log::info;
use serde::Deserialize;

use super::{Error, GitRepo, Release, ReleaseVersion};

#[derive(Deserialize, Debug)]
pub struct GlFile {
    pub name: String,
    pub path: String,
}

/// Where GitLab is: its REST API is under `/api/v4`.
pub const BASE_URL: &str = "https://gitlab.com";

pub struct Client<'a> {
    /// Base URL of the GitLab instance, without a trailing slash.
    base_url: &'a str,
}

impl Default for Client<'static> {
    fn default() -> Self {
        Self::with_base_url(BASE_URL)
    }
}

impl<'a> Client<'a> {
    pub fn with_base_url(base_url: &'a str) -> Self {
        Self { base_url }
    }

    pub fn tree_file(
        &self,
        repo: GitRepo<'_>,
        version: &ReleaseVersion,
        tree_path: &str,
        version_extractor: impl for<'b> Fn(&'b str) -> Option<&'b str>,
    ) -> Result<Release, Error> {
        let url = format!(
            "{base_url}/api/v4/projects/{repo}/repository/tree?path={tree_path}&per_page=100",
            base_url = self.base_url,
            repo = format!("{repo}").replace('/', "%2F"),
            tree_path = tree_path.replace('/', "%2F")
        );

        info!("Downloading {version:?} release metadata from {url}");

        // The listing is paginated: follow `x-next-page` until it is empty.
        let mut releases: Vec<GlFile> = Vec::new();
        let mut page = String::from("1");
        loop {
            let mut response = ureq()
                .get(&format!("{url}&page={page}"))
                .call()
                .map_err(Box::new)?;
            let next = response
                .headers()
                .get("x-next-page")
                .and_then(|h| h.to_str().ok())
                .unwrap_or_default()
                .trim()
                .to_owned();
            releases.extend(
                response
                    .body_mut()
                    .read_json::<Vec<GlFile>>()
                    .map_err(Box::new)?,
            );

            if next.is_empty() {
                break;
            }
            page = next;
        }

        let release = match version {
            ReleaseVersion::Latest => {
                releases.sort_by(|a, b| a.name.cmp(&b.name));
                releases.into_iter().next_back()
            }
            ReleaseVersion::Tag(tag) => {
                let sub = format!("{repo}-{tag}.", repo = repo.repo);
                releases.into_iter().find(|r| r.name.contains(&sub))
            }
        };

        let release = release.ok_or(Error::NoMatchingAsset)?;
        let version = version_extractor(&release.name)
            .ok_or(Error::NoMatchingAsset)?
            .to_owned();
        let filename = release.name;

        let url = format!(
            "{base_url}/{repo}/-/raw/main/{path}?ref_type=heads&inline=false",
            base_url = self.base_url,
            repo = repo,
            path = release.path
        );

        Ok(Release {
            version,
            filename,
            url,
        })
    }
}

/// A simple prefix+suffix file name based version extractor
pub fn filename_version<'a>(
    prefix: &'a str,
    suffix: &'a str,
) -> impl for<'b> Fn(&'b str) -> Option<&'b str> + 'a {
    move |filename| {
        filename
            .strip_prefix(prefix)
            .and_then(|s| s.strip_suffix(suffix))
    }
}

#[cfg(test)]
mod test {
    use mockito::{Matcher, Server, ServerGuard};

    use crate::downloader::{
        gitlab::{filename_version, Client},
        Error, GitRepo, ReleaseVersion,
    };

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/gitlab");

    const REPO: GitRepo<'static> = GitRepo {
        owner: "Ph42oN",
        repo: "dxvk-gplasync",
    };

    fn extractor() -> impl for<'b> Fn(&'b str) -> Option<&'b str> {
        filename_version("dxvk-gplasync-", ".tar.gz")
    }

    /// The listing in two pages, like GitLab serves it, each expected `hits` times.
    fn tree(server: &mut ServerGuard, hits: usize) -> [mockito::Mock; 2] {
        let mut page = |page: &str, next: &str| {
            server
                .mock(
                    "GET",
                    "/api/v4/projects/Ph42oN%2Fdxvk-gplasync/repository/tree",
                )
                .match_query(Matcher::AllOf(vec![
                    Matcher::UrlEncoded("path".into(), "releases".into()),
                    Matcher::UrlEncoded("page".into(), page.into()),
                ]))
                .with_header("x-page", page)
                .with_header("x-next-page", next)
                .with_body_from_file(format!("{FIXTURES}/dxvk-gplasync-tree-page-{page}.json"))
                .expect(hits)
                .create()
        };
        [page("1", "2"), page("2", "")]
    }

    #[test]
    fn latest_and_by_tag() {
        let mut server = Server::new();
        let pages = tree(&mut server, 2);
        let url = server.url();
        let client = Client::with_base_url(&url);

        let latest = client
            .tree_file(REPO, &ReleaseVersion::Latest, "releases", extractor())
            .unwrap();
        assert_eq!(latest.version, "v3.1.1-1");
        assert_eq!(latest.filename, "dxvk-gplasync-v3.1.1-1.tar.gz");
        assert_eq!(
            latest.url,
            format!(
                "{}/Ph42oN/dxvk-gplasync/-/raw/main/releases/dxvk-gplasync-v3.1.1-1.tar.gz?ref_type=heads&inline=false",
                server.url()
            )
        );

        let older = client
            .tree_file(
                REPO,
                &ReleaseVersion::Tag("v2.1-3".into()),
                "releases",
                extractor(),
            )
            .unwrap();
        assert_eq!(older.version, "v2.1-3");
        assert_eq!(older.filename, "dxvk-gplasync-v2.1-3.tar.gz");

        for page in pages {
            page.assert();
        }
    }

    #[test]
    fn unknown_tag() {
        let mut server = Server::new();
        tree(&mut server, 1);

        let err = Client::with_base_url(&server.url())
            .tree_file(
                REPO,
                &ReleaseVersion::Tag("v0.0-1".into()),
                "releases",
                extractor(),
            )
            .unwrap_err();

        assert!(matches!(err, Error::NoMatchingAsset), "{err:?}");
    }

    #[test]
    fn http_error() {
        let mut server = Server::new();
        server
            .mock("GET", Matcher::Any)
            .with_status(429)
            .with_body(r#"{"message":"Retry later"}"#)
            .create();

        let err = Client::with_base_url(&server.url())
            .tree_file(REPO, &ReleaseVersion::Latest, "releases", extractor())
            .unwrap_err();

        assert!(matches!(err, Error::ReleaseGet(_)), "{err:?}");
    }
}

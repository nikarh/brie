use brie_download::ureq;
use log::info;
use serde::Deserialize;

use super::{Error, GitRepo, Release, ReleaseVersion};

const ACCEPT_HEADER: &str = "application/vnd.github.v3+json";

#[derive(Deserialize, Debug)]
pub struct GhAsset {
    pub name: String,
    #[serde(alias = "archive_download_url")]
    pub browser_download_url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhWorkflowRun {
    id: u64,
}

#[derive(Deserialize)]
struct GhWorkflowRuns {
    workflow_runs: Vec<GhWorkflowRun>,
}

#[derive(Deserialize, Debug)]
struct GhArtifacts {
    artifacts: Vec<GhAsset>,
}

/// Where the GitHub REST API is.
pub const API_URL: &str = "https://api.github.com";

pub struct Client<'a> {
    /// Base URL of the REST API, without a trailing slash.
    api_url: &'a str,
    /// GitHub PAT
    token: Option<&'a str>,
}

impl<'a> Client<'a> {
    pub fn new(token: Option<&'a str>) -> Self {
        Self::with_api_url(API_URL, token)
    }

    pub fn with_api_url(api_url: &'a str, token: Option<&'a str>) -> Self {
        Self { api_url, token }
    }

    fn get_json<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T, Error> {
        let url = format!("{}{path}", self.api_url);
        info!("Getting {url}");

        let mut req = ureq().get(&url).header("Accept", ACCEPT_HEADER);
        if let Some(token) = self.token {
            req = req.header("Authorization", format!("Bearer {token}"));
        }

        Ok(req
            .call()
            .map_err(Box::new)?
            .body_mut()
            .read_json()
            .map_err(Box::new)?)
    }

    pub fn release(
        &self,
        repo: GitRepo<'_>,
        version: &ReleaseVersion,
        matcher: impl Fn(&GhAsset) -> bool,
    ) -> Result<Release, Error> {
        info!("Getting {version:?} release metadata of {repo}");
        let release: GhRelease = self.get_json(&match version {
            ReleaseVersion::Latest => format!("/repos/{repo}/releases/latest"),
            ReleaseVersion::Tag(tag) => format!("/repos/{repo}/releases/tags/{tag}"),
        })?;

        let asset = release
            .assets
            .into_iter()
            .find(matcher)
            .ok_or(Error::NoMatchingAsset)?;

        Ok(Release {
            version: release.tag_name,
            filename: asset.name,
            url: asset.browser_download_url,
        })
    }

    pub fn workflow_artifact(
        &self,
        repo: GitRepo<'_>,
        version: &ReleaseVersion,
        workflow_id: u64,
        matcher: impl Fn(&GhAsset) -> bool,
    ) -> Result<Release, Error> {
        let run_id = match version {
            ReleaseVersion::Latest => {
                info!("Getting the latest successful run of workflow {workflow_id} of {repo}");
                let response: GhWorkflowRuns = self.get_json(&format!(
                    "/repos/{repo}/actions/workflows/{workflow_id}/runs?status=success&per_page=1"
                ))?;
                let id = response
                    .workflow_runs
                    .first()
                    .ok_or(Error::NoMatchingAsset)?
                    .id;

                format!("{id}")
            }
            ReleaseVersion::Tag(tag) => tag.clone(),
        };

        info!("Getting artifacts of workflow run {run_id} of {repo}");
        let response: GhArtifacts =
            self.get_json(&format!("/repos/{repo}/actions/runs/{run_id}/artifacts"))?;

        let asset = response
            .artifacts
            .into_iter()
            .find(matcher)
            .ok_or(Error::NoMatchingAsset)?;

        Ok(Release {
            version: run_id,
            filename: asset.name,
            url: asset.browser_download_url,
        })
    }
}

/// A simple matcher that checks if the asset name ends with the given suffix.
pub fn with_suffix(suffix: &str) -> impl Fn(&GhAsset) -> bool + '_ {
    move |asset| asset.name.ends_with(suffix)
}

#[cfg(test)]
mod test {
    use brie_cfg::ReleaseVersion;
    use mockito::{Matcher, Server};

    use super::{with_suffix, Client, ACCEPT_HEADER};
    use crate::downloader::{Error, GitRepo};

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/github");

    fn fixture(name: &str) -> String {
        format!("{FIXTURES}/{name}")
    }

    const VKD3D: GitRepo<'static> = GitRepo {
        owner: "HansKristian-Work",
        repo: "vkd3d-proton",
    };

    const TKG: GitRepo<'static> = GitRepo {
        owner: "Frogging-Family",
        repo: "wine-tkg-git",
    };

    #[test]
    fn release_latest_and_by_tag() {
        let mut server = Server::new();
        let latest = server
            .mock(
                "GET",
                "/repos/HansKristian-Work/vkd3d-proton/releases/latest",
            )
            .match_header("Accept", ACCEPT_HEADER)
            .match_header("Authorization", Matcher::Missing)
            .with_body_from_file(fixture("vkd3d-proton-release-latest.json"))
            .create();
        let tagged = server
            .mock(
                "GET",
                "/repos/HansKristian-Work/vkd3d-proton/releases/tags/v2.9",
            )
            .with_body_from_file(fixture("vkd3d-proton-release-v2.9.json"))
            .create();

        let url = server.url();
        let client = Client::with_api_url(&url, None);
        let matcher = || with_suffix(".tar.zst");

        let release = client
            .release(VKD3D, &ReleaseVersion::Latest, matcher())
            .unwrap();
        assert_eq!(release.version, "v3.2");
        assert_eq!(release.filename, "vkd3d-proton-3.2.tar.zst");
        assert_eq!(
            release.url,
            "https://github.com/HansKristian-Work/vkd3d-proton/releases/download/v3.2/vkd3d-proton-3.2.tar.zst"
        );

        let release = client
            .release(VKD3D, &ReleaseVersion::Tag("v2.9".into()), matcher())
            .unwrap();
        assert_eq!(release.version, "v2.9");
        assert_eq!(release.filename, "vkd3d-proton-2.9.tar.zst");

        latest.assert();
        tagged.assert();
    }

    #[test]
    fn release_sends_the_token() {
        let mut server = Server::new();
        let mock = server
            .mock(
                "GET",
                "/repos/HansKristian-Work/vkd3d-proton/releases/latest",
            )
            .match_header("Authorization", "Bearer secret")
            .with_body_from_file(fixture("vkd3d-proton-release-latest.json"))
            .create();

        Client::with_api_url(&server.url(), Some("secret"))
            .release(VKD3D, &ReleaseVersion::Latest, with_suffix(".tar.zst"))
            .unwrap();

        mock.assert();
    }

    #[test]
    fn release_without_a_matching_asset() {
        let mut server = Server::new();
        server
            .mock(
                "GET",
                "/repos/HansKristian-Work/vkd3d-proton/releases/latest",
            )
            .with_body_from_file(fixture("vkd3d-proton-release-latest.json"))
            .create();

        let err = Client::with_api_url(&server.url(), None)
            .release(VKD3D, &ReleaseVersion::Latest, with_suffix(".zip"))
            .unwrap_err();

        assert!(matches!(err, Error::NoMatchingAsset), "{err:?}");
    }

    #[test]
    fn release_http_errors() {
        let mut server = Server::new();
        server
            .mock(
                "GET",
                "/repos/HansKristian-Work/vkd3d-proton/releases/tags/v0.0",
            )
            .with_status(404)
            .with_body(r#"{"message":"Not Found","status":"404"}"#)
            .create();
        server
            .mock(
                "GET",
                "/repos/HansKristian-Work/vkd3d-proton/releases/latest",
            )
            .with_status(403)
            .with_header("x-ratelimit-remaining", "0")
            .with_body(r#"{"message":"API rate limit exceeded","status":"403"}"#)
            .create();

        let url = server.url();
        let client = Client::with_api_url(&url, None);

        let not_found = client
            .release(VKD3D, &ReleaseVersion::Tag("v0.0".into()), |_| true)
            .unwrap_err();
        assert!(matches!(not_found, Error::ReleaseGet(_)), "{not_found:?}");

        let rate_limited = client
            .release(VKD3D, &ReleaseVersion::Latest, |_| true)
            .unwrap_err();
        assert!(
            matches!(rate_limited, Error::ReleaseGet(_)),
            "{rate_limited:?}"
        );
    }

    #[test]
    fn workflow_artifact_of_the_latest_successful_run() {
        let mut server = Server::new();
        let runs = server
            .mock(
                "GET",
                "/repos/Frogging-Family/wine-tkg-git/actions/workflows/11219483/runs",
            )
            .match_query(Matcher::AllOf(vec![
                Matcher::UrlEncoded("status".into(), "success".into()),
                Matcher::UrlEncoded("per_page".into(), "1".into()),
            ]))
            .with_body_from_file(fixture("wine-tkg-workflow-runs.json"))
            .create();
        let artifacts = server
            .mock(
                "GET",
                "/repos/Frogging-Family/wine-tkg-git/actions/runs/47595404570/artifacts",
            )
            .with_body_from_file(fixture("wine-tkg-run-artifacts.json"))
            .create();

        let release = Client::with_api_url(&server.url(), None)
            .workflow_artifact(
                TKG,
                &ReleaseVersion::Latest,
                11_219_483,
                with_suffix("wine-tkg-build"),
            )
            .unwrap();

        assert_eq!(release.version, "47595404570");
        assert_eq!(release.filename, "wine-tkg-build");
        assert_eq!(
            release.url,
            "https://api.github.com/repos/Frogging-Family/wine-tkg-git/actions/artifacts/15965808210/zip"
        );

        runs.assert();
        artifacts.assert();
    }

    #[test]
    fn workflow_artifact_of_a_pinned_run() {
        let mut server = Server::new();
        let runs = server
            .mock("GET", Matcher::Regex("/actions/workflows/".into()))
            .expect(0)
            .create();
        let artifacts = server
            .mock(
                "GET",
                "/repos/Frogging-Family/wine-tkg-git/actions/runs/47595404570/artifacts",
            )
            .with_body_from_file(fixture("wine-tkg-run-artifacts.json"))
            .create();

        let release = Client::with_api_url(&server.url(), None)
            .workflow_artifact(
                TKG,
                &ReleaseVersion::Tag("47595404570".into()),
                11_219_483,
                with_suffix("wine-tkg-build"),
            )
            .unwrap();

        assert_eq!(release.version, "47595404570");
        assert_eq!(release.filename, "wine-tkg-build");

        runs.assert();
        artifacts.assert();
    }

    #[test]
    fn workflow_without_successful_runs() {
        let mut server = Server::new();
        server
            .mock(
                "GET",
                "/repos/Frogging-Family/wine-tkg-git/actions/workflows/11219483/runs",
            )
            .match_query(Matcher::Any)
            .with_body(r#"{"workflow_runs":[]}"#)
            .create();

        let err = Client::with_api_url(&server.url(), None)
            .workflow_artifact(TKG, &ReleaseVersion::Latest, 11_219_483, |_| true)
            .unwrap_err();

        assert!(matches!(err, Error::NoMatchingAsset), "{err:?}");
    }
}

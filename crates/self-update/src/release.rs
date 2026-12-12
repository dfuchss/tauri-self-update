//! Release metadata: the GitHub repository, its release JSON and `SHA256SUMS`.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::version::Version;

/// The checksum file every release publishes (`sha256sum` output over the release files).
pub(crate) const SHA256SUMS: &str = "SHA256SUMS";

/// The GitHub repository whose releases the app updates from (`github.com/<owner>/<repo>`).
/// Release pages and downloads are only taken from its own release URLs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubRepo {
    owner: String,
    repo: String,
}

impl GitHubRepo {
    /// The repository `github.com/<owner>/<repo>`.
    #[must_use]
    pub fn new(owner: impl Into<String>, repo: impl Into<String>) -> GitHubRepo {
        GitHubRepo {
            owner: owner.into(),
            repo: repo.into(),
        }
    }

    /// GitHub API endpoint of the latest release (drafts and pre-releases are never "latest").
    #[must_use]
    pub fn latest_release_api(&self) -> String {
        format!(
            "https://api.github.com/repos/{}/{}/releases/latest",
            self.owner, self.repo
        )
    }

    /// The page of the latest release, shown when a release names no (acceptable) page of its
    /// own.
    #[must_use]
    pub fn latest_release_page(&self) -> String {
        format!("{}latest", self.releases_prefix())
    }

    /// Whether `url` is a page below the repository's releases.
    fn is_release_page(&self, url: &str) -> bool {
        url.starts_with(&self.releases_prefix())
    }

    /// Whether `url` is a download of one of the repository's releases.
    fn is_download(&self, url: &str) -> bool {
        url.starts_with(&format!("{}download/", self.releases_prefix()))
    }

    fn releases_prefix(&self) -> String {
        format!("https://github.com/{}/{}/releases/", self.owner, self.repo)
    }
}

#[derive(Deserialize)]
struct ReleaseJson {
    tag_name: String,
    html_url: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<AssetJson>,
}

#[derive(Deserialize)]
struct AssetJson {
    name: String,
    browser_download_url: String,
}

/// A release that can be offered as an update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Release {
    pub(crate) version: Version,
    pub(crate) page_url: String,
    /// Asset name to download URL; only URLs below the repository's release downloads.
    pub(crate) assets: BTreeMap<String, String>,
}

impl Release {
    /// Decodes `releases/latest` of `repo`. `Ok(None)` for drafts, pre-releases and tags that
    /// are no plain `vX.Y.Z` version; `Err` when the body is no release JSON at all.
    pub(crate) fn parse(body: &str, repo: &GitHubRepo) -> Result<Option<Release>, String> {
        let json: ReleaseJson =
            serde_json::from_str(body).map_err(|error| format!("bad release JSON: {error}"))?;
        if json.draft || json.prerelease {
            return Ok(None);
        }
        let Some(version) = Version::parse(&json.tag_name) else {
            return Ok(None);
        };
        let page_url = json
            .html_url
            .filter(|url| repo.is_release_page(url))
            .unwrap_or_else(|| repo.latest_release_page());
        let assets = json
            .assets
            .into_iter()
            .filter(|asset| repo.is_download(&asset.browser_download_url))
            .map(|asset| (asset.name, asset.browser_download_url))
            .collect();
        Ok(Some(Release {
            version,
            page_url,
            assets,
        }))
    }
}

/// Parses `sha256sum` output into file name (without directory) to lower case hex digest;
/// other lines are ignored.
pub(crate) fn parse_sha256sums(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let (digest, path) = line.trim().split_once(char::is_whitespace)?;
            let is_digest =
                digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit());
            // `sha256sum -b` marks binary mode with a `*` before the name.
            let path = path.trim_start().trim_start_matches('*');
            let name = path.rsplit('/').next().unwrap_or(path);
            (is_digest && !name.is_empty()).then(|| (name.to_string(), digest.to_ascii_lowercase()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> GitHubRepo {
        GitHubRepo::new("example", "demo")
    }

    const DIGEST: &str = "0123456789abcdef0123456789ABCDEF0123456789abcdef0123456789abcdef";

    fn release_json(tag: &str, extra: &str) -> String {
        format!(
            r#"{{"tag_name":"{tag}","html_url":"https://github.com/example/demo/releases/tag/{tag}",{extra}
            "assets":[
              {{"name":"demo-macos-arm64.zip","browser_download_url":"https://github.com/example/demo/releases/download/{tag}/demo-macos-arm64.zip","size":1}},
              {{"name":"SHA256SUMS","browser_download_url":"https://github.com/example/demo/releases/download/{tag}/SHA256SUMS"}},
              {{"name":"evil.zip","browser_download_url":"https://example.com/evil.zip"}}
            ]}}"#
        )
    }

    #[test]
    fn decodes_a_release_and_keeps_only_repository_downloads() {
        let release = Release::parse(&release_json("v0.2.0", ""), &repo())
            .unwrap()
            .unwrap();
        assert_eq!(release.version, Version::parse("0.2.0").unwrap());
        assert_eq!(
            release.page_url,
            "https://github.com/example/demo/releases/tag/v0.2.0"
        );
        assert_eq!(
            release.assets.keys().collect::<Vec<_>>(),
            ["SHA256SUMS", "demo-macos-arm64.zip"]
        );
    }

    #[test]
    fn ignores_drafts_prereleases_and_other_tags() {
        for (tag, extra) in [
            ("v0.2.0", r#""draft":true,"#),
            ("v0.2.0", r#""prerelease":true,"#),
            ("v0.2.0-rc.1", ""),
            ("nightly", ""),
        ] {
            assert_eq!(
                Release::parse(&release_json(tag, extra), &repo()).unwrap(),
                None
            );
        }
        assert!(Release::parse("<html>", &repo()).is_err());
    }

    #[test]
    fn computes_the_urls_of_the_repository() {
        assert_eq!(
            repo().latest_release_api(),
            "https://api.github.com/repos/example/demo/releases/latest"
        );
        assert!(repo().is_download("https://github.com/example/demo/releases/download/v1.0.0/x"));
        assert!(!repo().is_download("https://github.com/example/demo-fork/releases/download/x"));
        assert!(!repo().is_release_page("https://github.com/example/demo2/releases/tag/v1.0.0"));
    }

    #[test]
    fn foreign_release_page_falls_back() {
        let body = r#"{"tag_name":"v1.0.0","html_url":"https://example.com/x","assets":[]}"#;
        assert_eq!(
            Release::parse(body, &repo()).unwrap().unwrap().page_url,
            "https://github.com/example/demo/releases/latest"
        );
    }

    #[test]
    fn parses_sha256sum_output() {
        let text = format!(
            "{DIGEST}  demo-macos-arm64.zip\n{DIGEST} *dist/demo-macos-x86_64.zip\n\nnot a line\nabc  short.zip\n"
        );
        let sums = parse_sha256sums(&text);
        assert_eq!(sums.len(), 2);
        assert_eq!(sums["demo-macos-arm64.zip"], DIGEST.to_ascii_lowercase());
        assert!(sums.contains_key("demo-macos-x86_64.zip"));
    }
}

use anyhow::Context;
use git_cmd::Repo;
use url::Url;

#[derive(Debug, Clone)]
pub struct RepoUrl {
    pub scheme: String,
    pub host: String,
    port: Option<u16>,
    pub owner: String,
    pub name: String,
    pub path: String,
}

impl RepoUrl {
    pub fn new(git_host_url: &str) -> anyhow::Result<Self> {
        let git_host_url = git_host_url.trim_end_matches('/');
        let git_host_url = if git_host_url.ends_with(".git") {
            git_host_url.to_string()
        } else {
            format!("{git_host_url}.git")
        };
        new_url(&git_host_url).with_context(|| format!("cannot parse git url {git_host_url}"))
    }

    pub fn from_repo(repo: &Repo) -> Result<Self, anyhow::Error> {
        let url = repo
            .original_remote_url()
            .context("cannot determine origin url")?;
        Self::new(&url)
    }

    pub fn is_on_github(&self) -> bool {
        self.host.contains("github")
    }

    pub fn full_host(&self) -> String {
        format!("https://{}/{}/{}", self.host, self.owner, self.name)
    }

    /// Get GitHub/Gitea release link
    pub fn git_release_link(&self, prev_tag: &str, new_tag: &str) -> String {
        let host = self.full_host();

        if prev_tag == new_tag {
            format!("{host}/releases/tag/{new_tag}")
        } else {
            format!("{host}/compare/{prev_tag}...{new_tag}")
        }
    }

    pub fn git_pr_link(&self) -> String {
        let host = self.full_host();
        let pull_path = if self.is_on_github() { "pull" } else { "pulls" };
        format!("{host}/{pull_path}")
    }

    pub fn gitea_api_url(&self) -> String {
        let v1 = "api/v1/";
        if let Some(port) = self.port {
            format!("{}://{}:{}/{v1}", self.scheme, self.host, port)
        } else {
            format!("{}://{}/{v1}", self.scheme, self.host)
        }
    }

    pub fn gitlab_api_url(&self) -> String {
        let v4 = "api/v4/projects";
        let prj_path = urlencoding::encode(self.path.strip_prefix('/').unwrap_or(&self.path));
        let scheme = if self.scheme == "ssh" {
            "https"
        } else {
            self.scheme.as_str()
        };
        if let Some(port) = self.port {
            format!("{scheme}://{}:{port}/{v4}/{prj_path}", self.host)
        } else {
            format!("{scheme}://{}/{v4}/{prj_path}", self.host)
        }
    }
}

fn new_url(git_host_url: &str) -> anyhow::Result<RepoUrl> {
    let (scheme, host, port, path) = if git_host_url.contains("://") {
        let url = Url::parse(git_host_url)?;
        let host = url.host_str().context("cannot determine host")?.to_string();
        let path = url.path().to_string();
        // `git+ssh` is the old name of `ssh`
        let scheme = url.scheme().trim_start_matches("git+").to_string();
        (scheme, host, url.port(), path)
    } else {
        // The short form of ssh: `[user@]host:path`
        let (user_and_host, path) = git_host_url
            .split_once(':')
            .context("cannot determine host")?;
        let host = user_and_host
            .rsplit_once('@')
            .map_or(user_and_host, |(_user, host)| host);
        anyhow::ensure!(
            !host.contains(['/', '[']) && !path.contains('\\'),
            "a local path or an unsupported host"
        );
        ("ssh".to_string(), host.to_string(), None, path.to_string())
    };
    anyhow::ensure!(!host.is_empty(), "cannot determine host");

    let path = path.strip_suffix(".git").unwrap_or(&path).to_string();
    let (owner, name) = path
        .trim_start_matches('/')
        .split_once('/')
        .filter(|(owner, name)| !owner.is_empty() && !name.is_empty())
        .context("cannot determine owner and name of the repository")?;
    Ok(RepoUrl {
        owner: owner.to_string(),
        name: name.to_string(),
        host,
        port,
        scheme,
        path,
    })
}

#[cfg(test)]
mod tests {
    use super::RepoUrl;

    const GITHUB_REPO_URL: &str = "https://github.com/release-plz/release-plz";

    #[test]
    fn git_urls_are_parsed() {
        // (url, scheme, host, port, owner, name, path)
        let cases = [
            (
                "https://github.com/owner/repo",
                "https",
                "github.com",
                None,
                "owner",
                "repo",
                "/owner/repo",
            ),
            (
                "https://github.com/owner/repo.git",
                "https",
                "github.com",
                None,
                "owner",
                "repo",
                "/owner/repo",
            ),
            (
                "http://localhost:3000/owner/repo.git",
                "http",
                "localhost",
                Some(3000),
                "owner",
                "repo",
                "/owner/repo",
            ),
            (
                "https://user:token@example.com/owner/repo.git",
                "https",
                "example.com",
                None,
                "owner",
                "repo",
                "/owner/repo",
            ),
            (
                "https://example.com/group/sub/repo.git",
                "https",
                "example.com",
                None,
                "group",
                "sub/repo",
                "/group/sub/repo",
            ),
            (
                "git@github.com:owner/repo.git",
                "ssh",
                "github.com",
                None,
                "owner",
                "repo",
                "owner/repo",
            ),
            (
                "git@example.com:group/sub/repo.git",
                "ssh",
                "example.com",
                None,
                "group",
                "sub/repo",
                "group/sub/repo",
            ),
            (
                "ssh://git@example.com:2222/owner/repo.git",
                "ssh",
                "example.com",
                Some(2222),
                "owner",
                "repo",
                "/owner/repo",
            ),
            (
                "https://github.com/owner/repo.git/",
                "https",
                "github.com",
                None,
                "owner",
                "repo",
                "/owner/repo",
            ),
            (
                "git+ssh://git@example.com/owner/repo.git",
                "ssh",
                "example.com",
                None,
                "owner",
                "repo",
                "/owner/repo",
            ),
        ];
        for (url, scheme, host, port, owner, name, path) in cases {
            let repo = RepoUrl::new(url).unwrap_or_else(|err| panic!("{url}: {err:?}"));
            assert_eq!(
                (scheme, host, port, owner, name, path),
                (
                    repo.scheme.as_str(),
                    repo.host.as_str(),
                    repo.port,
                    repo.owner.as_str(),
                    repo.name.as_str(),
                    repo.path.as_str()
                ),
                "{url}"
            );
        }
    }

    #[test]
    fn local_paths_and_incomplete_urls_are_refused() {
        for url in [
            "",
            "repo",
            "/home/user/repo",
            "https://github.com",
            "https://github.com/repo",
            "git@github.com:repo",
            "/home/us:er/x/repo",
            "./a:b/c",
            r"C:\work\x/repo",
            "git@[::1]:owner/repo",
        ] {
            assert!(RepoUrl::new(url).is_err(), "{url}");
        }
    }

    #[test]
    fn gh_release_link_works_for_first_release() {
        let repo = RepoUrl::new(GITHUB_REPO_URL).unwrap();
        let tag = "v0.0.1";
        let expected_url = format!("{GITHUB_REPO_URL}/releases/tag/{tag}");
        // when we are at the first release, we have the prev_tag and the new_tag to be
        // the same as there is no other tag available.
        let release_link = repo.git_release_link(tag, tag);
        assert_eq!(expected_url, release_link);
    }

    #[test]
    fn gh_release_link_for_crates_already_published() {
        let repo = RepoUrl::new(GITHUB_REPO_URL).unwrap();
        let previous_tag = "v0.1.0";
        let next_tag = "v0.5.0";
        // when there is already a previous version, we should use the compare url, with the
        // ranging between the previous tag and the newest one
        let expected_url = format!("{GITHUB_REPO_URL}/compare/{previous_tag}...{next_tag}");
        let release_link = repo.git_release_link(previous_tag, next_tag);
        assert_eq!(expected_url, release_link);
    }

    #[test]
    fn gitlab_api_url() {
        let git_repo = RepoUrl::new("git@host.example.com:ab/cd/myproj.git").unwrap();
        assert_eq!(
            "https://host.example.com/api/v4/projects/ab%2Fcd%2Fmyproj",
            git_repo.gitlab_api_url()
        );

        let http_repo = RepoUrl::new("https://host.example.com/ab/cd/myproj.git").unwrap();
        assert_eq!(
            "https://host.example.com/api/v4/projects/ab%2Fcd%2Fmyproj",
            http_repo.gitlab_api_url()
        );
    }
}

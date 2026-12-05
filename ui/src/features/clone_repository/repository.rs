use std::path::PathBuf;

use ide_core::{CancellationToken, IdeResult};

use super::history::CloneHistory;

pub(super) struct CloneRequest {
    url: String,
    destination: PathBuf,
    depth: Option<u32>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum InvalidClone {
    MissingUrl,
    UrlWhitespace,
    InvalidUrl,
    MissingDirectory,
    RelativeDirectory,
    InvalidDepth,
}

impl CloneRequest {
    pub(super) fn new(url: &str, destination: &str, shallow_depth: Option<&str>) -> Result<Self, InvalidClone> {
        let url = url.trim();
        let destination = destination.trim();
        if url.is_empty() {
            return Err(InvalidClone::MissingUrl);
        }
        if url.chars().any(char::is_whitespace) {
            return Err(InvalidClone::UrlWhitespace);
        }
        if url.starts_with('-') {
            return Err(InvalidClone::InvalidUrl);
        }
        if destination.is_empty() {
            return Err(InvalidClone::MissingDirectory);
        }
        let destination = PathBuf::from(destination);
        if !destination.is_absolute() {
            return Err(InvalidClone::RelativeDirectory);
        }
        let depth = shallow_depth.map(parse_depth).transpose()?;
        Ok(Self { url: url.to_owned(), destination, depth })
    }

    pub(super) fn https_retry_url(&self) -> Option<String> {
        https_clone_url(&self.url)
    }
}

fn parse_depth(value: &str) -> Result<u32, InvalidClone> {
    let value = value.trim();
    value
        .parse::<u32>()
        .ok()
        .filter(|&depth| depth > 0 && value.bytes().all(|byte| byte.is_ascii_digit()))
        .ok_or(InvalidClone::InvalidDepth)
}

pub(super) fn folder_name(url: &str) -> String {
    let url = url.trim().split(['?', '#']).next().unwrap_or_default().trim_end_matches(['/', '\\']);
    let url = url
        .rsplit_once('.')
        .filter(|(_, extension)| extension.eq_ignore_ascii_case("git"))
        .map_or(url, |(base, _)| base)
        .trim_end_matches(['/', '\\']);
    let name = url.rsplit(['/', '\\', ':']).next().unwrap_or_default();
    let mut folder = String::new();
    let mut replacing = false;
    for character in name.chars() {
        if character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.') {
            folder.push(character);
            replacing = false;
        } else if !replacing {
            folder.push('-');
            replacing = true;
        }
    }
    folder.trim_start_matches(['.', '-']).to_owned()
}

/// Only offer a different transport for hosts where both forms identify the same repository.
pub(super) fn https_clone_url(url: &str) -> Option<String> {
    let url = url.trim();
    if url.chars().any(char::is_whitespace) {
        return None;
    }
    let (host, path) = if let Some((scheme, location)) = url.split_once("://") {
        if !scheme.eq_ignore_ascii_case("ssh") {
            return None;
        }
        let (authority, path) = location.split_once('/')?;
        let host_and_port = if let Some((user, address)) = authority.split_once('@') {
            if !valid_ssh_user(user) {
                return None;
            }
            address
        } else {
            authority
        };
        let host = if let Some((host, port)) = host_and_port.split_once(':') {
            if port.is_empty() || !port.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            host
        } else {
            host_and_port
        };
        (host, path)
    } else {
        let (user, location) = url.split_once('@')?;
        if !valid_ssh_user(user) {
            return None;
        }
        location.split_once(':')?
    };
    let host = host.to_ascii_lowercase();
    let path = path.trim_start_matches('/');
    if path.is_empty() || !matches!(host.as_str(), "github.com" | "gitlab.com" | "bitbucket.org" | "codeberg.org") {
        return None;
    }
    Some(format!("https://{host}/{path}"))
}

fn valid_ssh_user(user: &str) -> bool {
    !user.is_empty() && user.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
}

pub(super) fn is_ssh_access_error(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    ["repository not found", "permission denied (publickey", "could not read from remote repository"]
        .into_iter()
        .any(|reason| message.contains(reason))
}

pub(super) fn execute(
    request: CloneRequest,
    cancel: &CancellationToken,
    progress: &dyn Fn(String),
) -> IdeResult<PathBuf> {
    ide_vcs::clone(&request.url, &request.destination, request.depth, false, cancel, progress)?;
    CloneHistory::remember(&request.url, &request.destination);
    Ok(request.destination)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clone_depth_matches_the_legacy_unsigned_integer_range() {
        assert_eq!(parse_depth(" 1 "), Ok(1));
        assert_eq!(parse_depth("4294967295"), Ok(u32::MAX));
        for invalid in ["", "0", "-1", "+1", "1.0", "1e2", "4294967296"] {
            assert_eq!(parse_depth(invalid), Err(InvalidClone::InvalidDepth), "{invalid:?}");
        }
    }

    #[test]
    fn suggests_the_same_names_as_the_legacy_clone_form() {
        assert_eq!(folder_name("https://example.test/team/my-repo.GIT/?ref=main"), "my-repo");
        assert_eq!(folder_name("git@example.test:team/repo"), "repo");
        assert_eq!(folder_name("file:///tmp/.folder+++name.git"), "folder-name");
        assert_eq!(folder_name("file:///tmp/repo++"), "repo-");
        assert_eq!(folder_name(""), "");
    }

    #[test]
    fn retries_supported_ssh_urls_over_https() {
        for (ssh, https) in [
            ("git@github.com:team/repo.git", "https://github.com/team/repo.git"),
            (" ssh://git@GitLab.com:2222//team/repo ", "https://gitlab.com/team/repo"),
            ("ssh://bitbucket.org/team/repo", "https://bitbucket.org/team/repo"),
            ("user.name@codeberg.org:/team/repo", "https://codeberg.org/team/repo"),
        ] {
            assert_eq!(https_clone_url(ssh).as_deref(), Some(https), "{ssh}");
        }
        for url in [
            "https://github.com/team/repo.git",
            "git@github.com.example.test:team/repo.git",
            "ssh://git@github.com:invalid/team/repo.git",
            "ssh://git@github.com:/team/repo.git",
            "ssh://git@github.com@other.test/team/repo.git",
            "git@github.com:/",
        ] {
            assert_eq!(https_clone_url(url), None, "{url}");
        }
    }

    #[test]
    fn identifies_the_legacy_ssh_retry_errors() {
        for reason in
            ["Repository NOT FOUND", "Permission denied (publickey).", "fatal: Could not read from remote repository."]
        {
            assert!(is_ssh_access_error(reason), "{reason}");
        }
        assert!(!is_ssh_access_error("destination path already exists"));
    }
}

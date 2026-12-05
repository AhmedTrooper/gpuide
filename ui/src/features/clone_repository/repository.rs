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
}

use std::path::PathBuf;

use ide_core::{CancellationToken, IdeResult};

pub(super) struct CloneRequest {
    url: String,
    destination: PathBuf,
}

impl CloneRequest {
    pub(super) fn new(url: &str, destination: &str) -> Option<Self> {
        let url = url.trim();
        let destination = PathBuf::from(destination.trim());
        if url.is_empty() || url.starts_with('-') || url.chars().any(char::is_whitespace) || !destination.is_absolute()
        {
            return None;
        }
        Some(Self { url: url.to_owned(), destination })
    }
}

pub(super) fn folder_name(url: &str) -> String {
    let url = url.trim().split(['?', '#']).next().unwrap_or_default().trim_end_matches(['/', '\\']);
    let name = url.rsplit(['/', '\\', ':']).next().unwrap_or_default();
    let name = name.strip_suffix(".git").unwrap_or(name);
    name.chars()
        .map(
            |character| {
                if character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.') { character } else { '-' }
            },
        )
        .collect::<String>()
        .trim_start_matches(['.', '-'])
        .to_owned()
}

pub(super) fn execute(
    request: CloneRequest,
    cancel: &CancellationToken,
    progress: &dyn Fn(String),
) -> IdeResult<PathBuf> {
    ide_vcs::clone(&request.url, &request.destination, None, false, cancel, progress)?;
    Ok(request.destination)
}

use gpui::{IntoElement, ParentElement, Styled};
use gpuikit::elements::{empty::empty, typography::text};
use gpuikit::layout::{centered, v_stack};

use crate::platform::text::Texts;

pub(crate) fn view(texts: &Texts, actions: impl IntoElement, error: Option<&str>) -> impl IntoElement {
    let welcome = empty().title(texts.welcome).description(texts.open_folder).action(actions);
    let mut content = v_stack().gap_2().items_center().child(welcome);
    if let Some(error) = error {
        content = content.child(text(texts.cannot_open_project).destructive()).child(text(error.to_owned()).muted());
    }
    centered(content).size_full()
}

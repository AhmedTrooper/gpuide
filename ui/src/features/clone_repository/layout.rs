use gpui::{
    App, FocusHandle, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, px,
    rems,
};
use gpuikit::elements::{
    form::{FormContext, WithFormContext},
    label::label,
    list::{List, ListEntry},
    sidebar::sidebar,
};
use gpuikit::icons::Icons;
use gpuikit::layout::{h_stack, v_stack};
use gpuikit::theme::{ActiveTheme, Themeable};

use crate::platform::text::Texts;

// Standalone clone window dimensions and label grid from the legacy dialog.
pub(super) const DEFAULT_SIZE: (f32, f32) = (920., 620.);
pub(super) const MIN_SIZE: (f32, f32) = (640., 420.);
const LABEL_WIDTH: f32 = 112.;
const LABEL_GAP: f32 = 12.;
pub(super) const FIELD_INDENT: f32 = LABEL_WIDTH + LABEL_GAP;

pub(super) fn sources(texts: &Texts, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    let repository_url = texts.repository_url;
    let source = ListEntry::item("repository-url", move |_, cx| {
        h_stack()
            .items_center()
            .gap_2()
            .child(Icons::commit().size(px(16.)).text_color(cx.theme().fg()))
            .child(repository_url)
            .into_any_element()
    })
    .selected(true);
    let list = List::new("clone-sources", vec![source]).item_height(px(24.)).font_size(px(13.)).render(window, cx);
    sidebar("clone-sources-panel").label(texts.clone_source).width(rems(13.75)).never_overlay().child(list)
}

pub(super) fn row(
    id: &'static str,
    caption: &'static str,
    focus: Option<FocusHandle>,
    content: impl IntoElement,
) -> impl IntoElement {
    let context = FormContext::new().name(caption.trim_end_matches([':', '：']));
    let mut name = h_stack().id(id).w(px(LABEL_WIDTH)).flex_none().child(label(caption));
    if let Some(focus) = focus {
        name = name.on_click(move |_, window, cx| window.focus(&focus, cx));
    }
    h_stack()
        .min_h(px(28.))
        .items_center()
        .gap(px(LABEL_GAP))
        .child(name)
        .child(v_stack().flex_1().min_w_0().child(WithFormContext::new(context, content)))
}

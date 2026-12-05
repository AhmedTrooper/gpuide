use gpui::{
    App, AppContext, ClickEvent, Context, Entity, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, WeakEntity, Window, px, rems,
};
use gpuikit::a11y::{A11y, Announce};
use gpuikit::elements::{
    button::Button,
    icon_button::IconButton,
    popover::{PopoverState, popover},
    tooltip::tooltip,
};
use gpuikit::icons::Icons;
use gpuikit::layout::{h_stack, v_stack};

use super::CloneRepository;

pub(super) fn menu(urls: Vec<String>, label: &'static str, cx: &mut Context<CloneRepository>) -> Entity<PopoverState> {
    let form = cx.weak_entity();
    let trigger_form = form.clone();
    cx.new(|_| {
        PopoverState::new(
            popover("recent-repository-urls")
                .trigger(move |_, _| arrow(label, Some(trigger_form.clone())).into_any_element())
                .content(move |_, _| {
                    v_stack()
                        .gap_1()
                        .children(urls.iter().enumerate().map(|(index, url)| {
                            let form = form.clone();
                            let url = url.clone();
                            let display = if url.chars().count() > 46 {
                                format!("{}…", url.chars().take(45).collect::<String>())
                            } else {
                                url.clone()
                            };
                            Button::new(("recent-url", index), display).tooltip(tooltip(url.clone())).on_click(
                                move |_, window, cx| {
                                    let _ = form.update(cx, |form, cx| form.choose_recent_url(&url, window, cx));
                                },
                            )
                        }))
                        .into_any_element()
                }),
        )
    })
}

pub(super) fn arrow(label: &'static str, form: Option<WeakEntity<CloneRepository>>) -> impl IntoElement {
    let enabled = form.is_some();
    let a11y = A11y::new(Role::Button).name(label);
    let a11y = if enabled { a11y.focusable() } else { a11y.not_focusable("no selectable recent URLs") };
    let activate = move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
        cx.stop_propagation();
        if let Some(form) = &form {
            let _ = form.update(cx, |form, cx| form.toggle_recent_urls(window, cx));
        }
    };
    h_stack().id("recent-urls-button").max_h(px(26.)).announce(a11y).on_click(activate.clone()).child(
        IconButton::new("chevron", Icons::chevron_down())
            .width(rems(2.125))
            .height(rems(1.625))
            .icon_size(rems(0.875))
            .disabled(!enabled)
            .tooltip(tooltip(label))
            .on_click(activate),
    )
}

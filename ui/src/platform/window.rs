use gpui::{
    App, ClickEvent, InteractiveElement, IntoElement, MouseButton, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, WindowButton, WindowButtonLayout, px, rems,
};
use gpuikit::a11y::{A11y, Announce};
use gpuikit::elements::{icon_button::IconButton, tooltip::tooltip, typography::text};
use gpuikit::icons::Icons;
use gpuikit::layout::h_stack;
use gpuikit::theme::{ActiveTheme, Themeable, focus_ring};

use super::text::Texts;

pub(crate) const CUSTOM_TITLE_BAR: bool = !cfg!(target_os = "macos");

pub(crate) fn shows_title_bar(window: &Window) -> bool {
    CUSTOM_TITLE_BAR
        && (!cfg!(any(target_os = "linux", target_os = "freebsd"))
            || matches!(window.window_decorations(), gpui::Decorations::Client { .. }))
}

pub(crate) fn title_bar(title: SharedString, texts: &Texts, window: &Window, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let layout = button_layout(cx);
    let width = if window.viewport_size().width <= px(560.) { rems(2.25) } else { rems(2.875) };
    let restored = window.is_maximized() || window.is_fullscreen();
    let caption = |button| control(button, restored, width, texts, cx);

    h_stack()
        .h(px(40.))
        .flex_none()
        .items_center()
        .bg(theme.surface_secondary())
        .border_b_1()
        .border_color(theme.border())
        .children(layout.left.into_iter().flatten().map(caption))
        .child(
            h_stack()
                .h_full()
                .flex_1()
                .min_w_0()
                .items_center()
                .px_3()
                .on_mouse_down(MouseButton::Left, |event, window, _| {
                    if event.click_count == 2 {
                        toggle_maximize(window);
                    } else {
                        window.start_window_move();
                    }
                })
                .child(text(title).truncate(true)),
        )
        .children(layout.right.into_iter().flatten().map(caption))
}

fn button_layout(cx: &App) -> WindowButtonLayout {
    use WindowButton::{Close, Maximize, Minimize};

    let right = [Some(Minimize), Some(Maximize), Some(Close)];
    let Some(layout) = cx.button_layout() else {
        return WindowButtonLayout { left: [None; 3], right };
    };
    if right.into_iter().all(|button| layout.left.contains(&button) || layout.right.contains(&button)) {
        layout
    } else if layout.left.contains(&Some(Close)) {
        WindowButtonLayout { left: [Some(Close), Some(Minimize), Some(Maximize)], right: [None; 3] }
    } else {
        WindowButtonLayout { left: [None; 3], right }
    }
}

fn control(button: WindowButton, restored: bool, width: gpui::Rems, texts: &Texts, cx: &App) -> impl IntoElement {
    let (icon, label) = match button {
        WindowButton::Close => (Icons::cross_2(), texts.close_window),
        WindowButton::Minimize => (Icons::minus(), texts.minimize_window),
        WindowButton::Maximize if restored => (Icons::copy(), texts.restore_window),
        WindowButton::Maximize => (Icons::square(), texts.maximize_window),
    };
    let accent = cx.theme().accent();
    let activate = move |_: &ClickEvent, window: &mut Window, _: &mut App| match button {
        WindowButton::Close => window.remove_window(),
        WindowButton::Minimize => window.minimize_window(),
        WindowButton::Maximize => toggle_maximize(window),
    };
    h_stack()
        .id(button.id())
        .flex_none()
        .announce(A11y::new(Role::Button).name(label).focusable())
        .focus_visible(move |style| style.shadow(focus_ring(accent)))
        .on_click(activate)
        .child(
            IconButton::new("icon", icon)
                .width(width)
                .height(rems(2.5))
                .icon_size(rems(1.))
                .tooltip(tooltip(label))
                .on_click(activate),
        )
}

fn toggle_maximize(window: &mut Window) {
    if window.is_fullscreen() {
        window.toggle_fullscreen();
    } else {
        window.zoom_window();
    }
}

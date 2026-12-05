use std::future::Future;
use std::path::{Path, PathBuf};

use gpui::{
    App, AppContext, Bounds, Context, FocusHandle, InteractiveElement, IntoElement, KeyBinding, ParentElement,
    PathPromptOptions, Render, Styled, TitlebarOptions, Window, WindowBounds, WindowDecorations, WindowHandle,
    WindowOptions, actions, px, size,
};
use gpuikit::elements::{
    button::Button,
    typography::{h4, text},
};
use gpuikit::layout::{h_stack, justified_row, v_stack};
use gpuikit::theme::{ActiveTheme, Themeable};

use crate::features::{
    clone_repository::{self, CloneRepository},
    welcome,
};
use crate::platform::text::Texts;
use crate::platform::theme;
use crate::platform::window::{CUSTOM_TITLE_BAR, shows_title_bar, title_bar};

const APP_NAME: &str = "OpenIDEA";

actions!(file, [OpenProject]);
actions!(vcs, [Clone]);

pub(crate) fn open(project: Option<PathBuf>, texts: &'static Texts, cx: &mut App) {
    clone_repository::bind(cx);
    if cfg!(target_os = "macos") {
        cx.bind_keys([KeyBinding::new("cmd-alt-shift-o", OpenProject, None)]);
    }
    let options = WindowOptions {
        app_id: Some("gpuide".to_owned()),
        titlebar: (!CUSTOM_TITLE_BAR).then(|| TitlebarOptions { title: Some(APP_NAME.into()), ..Default::default() }),
        window_decorations: CUSTOM_TITLE_BAR.then_some(WindowDecorations::Client),
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(820.), px(520.)), cx))),
        window_min_size: Some(size(px(320.), px(240.))),
        ..Default::default()
    };
    if let Err(error) = cx.open_window(options, |window, cx| cx.new(|cx| Workbench::new(project, texts, window, cx))) {
        eprintln!("{APP_NAME}: {error:#}");
        cx.quit();
        return;
    }
    cx.activate(true);
}

struct Workbench {
    texts: &'static Texts,
    project: Option<PathBuf>,
    open_button: FocusHandle,
    opening: bool,
    open_error: Option<String>,
    clone_window: Option<WindowHandle<CloneRepository>>,
}

impl Workbench {
    fn new(
        initial_project: Option<PathBuf>,
        texts: &'static Texts,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        window.set_window_title(APP_NAME);
        if CUSTOM_TITLE_BAR {
            window.request_decorations(WindowDecorations::Client);
        }
        let mut workbench = Self {
            texts,
            project: None,
            open_button: cx.focus_handle(),
            opening: false,
            open_error: None,
            clone_window: None,
        };
        cx.observe_window_appearance(window, |_, window, cx| {
            theme::install(window.appearance(), cx);
            cx.notify();
        })
        .detach();
        cx.observe_button_layout_changed(window, |_, _, cx| cx.notify()).detach();
        cx.observe_window_bounds(window, |_, _, cx| cx.notify()).detach();
        cx.on_release(|workbench, cx| {
            if let Some(clone_window) = workbench.clone_window.take() {
                let _ = clone_window.update(cx, |_, window, _| window.remove_window());
            }
        })
        .detach();
        if let Some(path) = initial_project {
            workbench.select_project(std::future::ready(Ok(Some(path))), window, cx);
        } else {
            window.focus(&workbench.open_button, cx);
        }
        workbench
    }

    fn choose_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.opening {
            return;
        }
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(self.texts.open_project.into()),
        });
        self.select_project(
            async move {
                picker
                    .await
                    .map_err(|error| error.to_string())?
                    .map(|paths| paths.and_then(|paths| paths.into_iter().next()))
                    .map_err(|error| error.to_string())
            },
            window,
            cx,
        );
    }

    fn clone_repository(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.opening
            || self
                .clone_window
                .as_ref()
                .is_some_and(|handle| handle.update(cx, |_, window, _| window.activate_window()).is_ok())
        {
            return;
        }
        let Some(parent) = window.window_handle().downcast::<Self>() else {
            return;
        };
        self.open_error = None;
        let result = clone_repository::open(
            self.texts,
            self.project.as_deref().and_then(Path::parent).map(Path::to_path_buf),
            move |path, cx| {
                let _ = parent.update(cx, |workbench, window, cx| {
                    window.activate_window();
                    workbench.select_project(std::future::ready(Ok(Some(path))), window, cx);
                });
            },
            cx,
        );
        match result {
            Ok(handle) => self.clone_window = Some(handle),
            Err(error) => self.open_error = Some(error),
        }
        cx.notify();
    }

    fn select_project(
        &mut self,
        selection: impl Future<Output = Result<Option<PathBuf>, String>> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.opening = true;
        self.open_error = None;
        cx.notify();

        let not_a_folder = self.texts.not_a_folder;
        cx.spawn_in(window, async move |this, cx| {
            let result = match selection.await {
                Ok(Some(path)) => {
                    cx.background_executor()
                        .spawn(async move {
                            let path = path.canonicalize().map_err(|error| error.to_string())?;
                            if path.is_dir() { Ok(Some(path)) } else { Err(not_a_folder.to_owned()) }
                        })
                        .await
                }
                result => result,
            };
            let _ = this.update_in(cx, |workbench, window, cx| {
                workbench.opening = false;
                match result {
                    Ok(Some(project)) => {
                        let name = project.file_name().unwrap_or(project.as_os_str()).to_string_lossy();
                        window.set_window_title(&format!("{name} — {APP_NAME}"));
                        workbench.project = Some(project);
                    }
                    Ok(None) => {}
                    Err(error) => workbench.open_error = Some(error),
                }
                window.focus(&workbench.open_button, cx);
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Workbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = Button::new("open-project", if self.opening { self.texts.opening } else { self.texts.open })
            .disabled(self.opening)
            .focus_handle(self.open_button.clone())
            .on_click(cx.listener(|workbench, _, window, cx| workbench.choose_project(window, cx)));
        let actions = h_stack().gap_2().items_center().flex_wrap().child(button).child(
            Button::new("clone-repository", self.texts.clone_repository)
                .disabled(self.opening)
                .on_click(cx.listener(|workbench, _, window, cx| workbench.clone_repository(window, cx))),
        );
        let content = if let Some(project) = &self.project {
            let title = project.file_name().unwrap_or(project.as_os_str()).to_string_lossy().into_owned();
            let mut content = v_stack()
                .p_4()
                .gap_2()
                .child(justified_row(h4(title).truncate(true), actions).gap_2().items_center().flex_none())
                .child(text(project.display().to_string()).muted().truncate(true));
            if let Some(error) = &self.open_error {
                content = content
                    .child(text(self.texts.cannot_open_project).destructive())
                    .child(text(error.clone()).muted());
            }
            content.into_any_element()
        } else {
            welcome::view(self.texts, actions, self.open_error.as_deref()).into_any_element()
        };

        let mut frame = v_stack()
            .size_full()
            .bg(cx.theme().bg())
            .on_action(cx.listener(|workbench, _: &OpenProject, window, cx| workbench.choose_project(window, cx)))
            .on_action(cx.listener(|workbench, _: &Clone, window, cx| workbench.clone_repository(window, cx)));
        if shows_title_bar(window) {
            let title = self.project.as_ref().map_or_else(
                || self.texts.welcome.into(),
                |path| path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned().into(),
            );
            frame = frame.child(title_bar(title, self.texts, window, cx));
        }
        frame.child(
            v_stack().flex_1().min_h_0().p(px(6.)).child(
                v_stack().size_full().rounded(px(10.)).overflow_hidden().bg(cx.theme().surface()).child(content),
            ),
        )
    }
}

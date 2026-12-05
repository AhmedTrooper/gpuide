mod history;
mod layout;
mod progress;
mod recent_urls;
mod repository;

use std::path::PathBuf;

use gpui::{
    App, AppContext, Bounds, Context, Entity, Focusable, InteractiveElement, IntoElement, KeyBinding, ParentElement,
    PathPromptOptions, Render, Styled, TitlebarOptions, Window, WindowBounds, WindowHandle, WindowOptions, actions, px,
    size,
};
use gpuikit::a11y::{FocusNext, FocusPrevious};
use gpuikit::elements::{
    button::Button,
    checkbox::Checkbox,
    field::field,
    form::{FormContext, WithFormContext},
    popover::{PopoverChanged, PopoverState},
    scroll_area::scroll_area,
    text_field::{Adornment, TextField},
    typography::text,
};
use gpuikit::input::{InputState, InputStateEvent, SubmitOn};
use gpuikit::layout::{h_stack, v_stack};
use gpuikit::theme::{ActiveTheme, Themeable};
use gpuikit::traits::control_sized::ControlSized;
use gpuikit::traits::disableable::Disableable;
use history::CloneHistory;
use ide_core::CancellationToken;
use progress::CloneProgress;
use repository::{CloneRequest, InvalidClone};
use tokio::sync::watch;

use crate::platform::text::Texts;

actions!(vcs, [CancelClone]);

type OnCloned = Box<dyn FnOnce(PathBuf, &mut App)>;

pub(crate) fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", CancelClone, Some("CloneRepository")),
        KeyBinding::new("escape", CancelClone, Some("CloneRepository > Input")),
        KeyBinding::new("secondary-w", CancelClone, Some("CloneRepository")),
        KeyBinding::new("tab", FocusNext, Some("CloneRepository > Input")),
        KeyBinding::new("shift-tab", FocusPrevious, Some("CloneRepository > Input")),
    ]);
}

pub(crate) fn open(
    texts: &'static Texts,
    fallback_parent: Option<PathBuf>,
    on_cloned: impl FnOnce(PathBuf, &mut App) + 'static,
    cx: &mut App,
) -> Result<WindowHandle<CloneRepository>, String> {
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions { title: Some(texts.get_from_vcs.into()), ..Default::default() }),
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(layout::DEFAULT_SIZE.0), px(layout::DEFAULT_SIZE.1)),
            cx,
        ))),
        window_min_size: Some(size(px(layout::MIN_SIZE.0), px(layout::MIN_SIZE.1))),
        is_minimizable: false,
        ..Default::default()
    };
    cx.open_window(options, |window, cx| {
        cx.new(|cx| CloneRepository::new(texts, fallback_parent, Box::new(on_cloned), window, cx))
    })
    .map_err(|error| error.to_string())
}

struct RunningClone {
    cancel: CancellationToken,
    progress: CloneProgress,
}

pub(crate) struct CloneRepository {
    texts: &'static Texts,
    url: Entity<InputState>,
    directory: Entity<InputState>,
    shallow: Entity<Checkbox>,
    depth: Entity<InputState>,
    parent: Option<PathBuf>,
    directory_edited: bool,
    recent_menu: Option<Entity<PopoverState>>,
    browsing: bool,
    running: Option<RunningClone>,
    error: Option<String>,
    https_retry: Option<String>,
    on_cloned: Option<OnCloned>,
}

impl CloneRepository {
    fn new(
        texts: &'static Texts,
        fallback_parent: Option<PathBuf>,
        on_cloned: OnCloned,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let url = cx.new(|cx| InputState::new_singleline(cx).submit_on(SubmitOn::Enter));
        let directory = cx.new(|cx| InputState::new_singleline(cx).submit_on(SubmitOn::Enter));
        let shallow = cx.new(|_| Checkbox::new("shallow", false).label(texts.shallow_clone));
        let depth = cx.new(|cx| {
            let mut input = InputState::new_singleline(cx).submit_on(SubmitOn::Enter);
            input.set_content_silent("1", cx);
            input
        });
        cx.observe(&shallow, |_, _, cx| cx.notify()).detach();
        for input in [&url, &directory, &depth] {
            cx.observe(input, |_, _, cx| cx.notify()).detach();
            cx.subscribe_in(input, window, |form, source, event: &InputStateEvent, window, cx| match event {
                InputStateEvent::Submit => form.run(window, cx),
                InputStateEvent::TextChanged if source.entity_id() == form.url.entity_id() => {
                    form.suggest_directory(cx)
                }
                InputStateEvent::TextChanged if source.entity_id() == form.directory.entity_id() => {
                    form.directory_edited = true
                }
                _ => {}
            })
            .detach();
        }
        let history = cx.background_executor().spawn(async { CloneHistory::load() });
        cx.spawn_in(window, async move |view, cx| {
            let history = history.await;
            let _ = view.update_in(cx, |form, window, cx| {
                if form.parent.is_none() {
                    form.parent = history.parent.or(fallback_parent);
                    form.suggest_directory(cx);
                }
                if !history.urls.is_empty() {
                    let menu = recent_urls::menu(history.urls, texts.recent_repo_urls, cx);
                    cx.subscribe_in(&menu, window, |form, _, event: &PopoverChanged, window, cx| {
                        if !event.open && form.running.is_none() && !form.browsing {
                            let url = form.url.focus_handle(cx);
                            let directory = form.directory.focus_handle(cx);
                            let depth = form.depth.focus_handle(cx);
                            window.defer(cx, move |window, cx| {
                                if !directory.is_focused(window) && !depth.is_focused(window) {
                                    window.focus(&url, cx);
                                }
                            });
                        }
                    })
                    .detach();
                    form.recent_menu = Some(menu);
                }
                cx.notify();
            });
        })
        .detach();
        window.focus(&url.focus_handle(cx), cx);
        Self {
            texts,
            url,
            directory,
            shallow,
            depth,
            parent: None,
            directory_edited: false,
            recent_menu: None,
            browsing: false,
            running: None,
            error: None,
            https_retry: None,
            on_cloned: Some(on_cloned),
        }
    }

    fn suggest_directory(&mut self, cx: &mut Context<Self>) {
        if self.directory_edited || self.running.is_some() {
            return;
        }
        let name = repository::folder_name(self.url.read(cx).content());
        let destination = match &self.parent {
            Some(parent) if name.is_empty() => parent.clone(),
            Some(parent) => parent.join(name),
            None => PathBuf::from(name),
        };
        self.directory.update(cx, |state, cx| state.set_content_silent(destination.to_string_lossy(), cx));
    }

    fn choose_recent_url(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.close_recent_urls(cx);
        self.url.update(cx, |state, cx| state.set_content_silent(url, cx));
        self.suggest_directory(cx);
        window.focus(&self.url.focus_handle(cx), cx);
    }

    fn toggle_recent_urls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.browsing
            && self.running.is_none()
            && let Some(menu) = &self.recent_menu
        {
            menu.update(cx, |menu, cx| menu.toggle(window, cx));
        }
    }

    fn close_recent_urls(&self, cx: &mut Context<Self>) -> bool {
        if let Some(menu) = &self.recent_menu
            && menu.read(cx).is_open()
        {
            menu.update(cx, |menu, cx| menu.close(cx));
            true
        } else {
            false
        }
    }

    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.browsing || self.running.is_some() {
            return;
        }
        self.browsing = true;
        self.error = None;
        self.close_recent_urls(cx);
        cx.notify();
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(self.texts.pick_clone_parent.into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            let choice = picker.await.map_err(|error| error.to_string()).and_then(|choice| {
                choice.map(|paths| paths.and_then(|paths| paths.into_iter().next())).map_err(|error| error.to_string())
            });
            let _ = view.update_in(cx, |form, window, cx| {
                form.browsing = false;
                match choice {
                    Ok(Some(parent)) => {
                        form.parent = Some(parent);
                        form.directory_edited = false;
                        form.suggest_directory(cx);
                    }
                    Ok(None) => {}
                    Err(error) => form.error = Some(error),
                }
                window.focus(&form.directory.focus_handle(cx), cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn request(&self, cx: &App) -> Result<CloneRequest, InvalidClone> {
        self.request_for_url(self.url.read(cx).content(), cx)
    }

    fn request_for_url(&self, url: &str, cx: &App) -> Result<CloneRequest, InvalidClone> {
        let depth = self.shallow.read(cx).is_checked().then(|| self.depth.read(cx).content());
        CloneRequest::new(url, self.directory.read(cx).content(), depth)
    }

    fn retry_url(&self, cx: &App) -> Option<&str> {
        let retry = self.https_retry.as_deref()?;
        (repository::https_clone_url(self.url.read(cx).content()).as_deref() == Some(retry)).then_some(retry)
    }

    fn validation_message(&self, error: InvalidClone) -> &'static str {
        match error {
            InvalidClone::MissingUrl => self.texts.enter_repo_url,
            InvalidClone::UrlWhitespace => self.texts.repo_url_spaces,
            InvalidClone::InvalidUrl => self.texts.invalid_repo_url,
            InvalidClone::MissingDirectory => self.texts.choose_clone_dir,
            InvalidClone::RelativeDirectory => self.texts.absolute_clone_dir,
            InvalidClone::InvalidDepth => self.texts.invalid_clone_depth,
        }
    }

    fn run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(request) = self.request(cx) else {
            return;
        };
        self.start_clone(request, window, cx);
    }

    fn retry_with_https(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(url) = self.retry_url(cx)
            && let Ok(request) = self.request_for_url(url, cx)
        {
            self.start_clone(request, window, cx);
        }
    }

    fn start_clone(&mut self, request: CloneRequest, window: &mut Window, cx: &mut Context<Self>) {
        if self.running.is_some() || self.browsing {
            return;
        }
        self.close_recent_urls(cx);
        self.error = None;
        self.https_retry = None;
        let https_retry = request.https_retry_url();
        let cancel = CancellationToken::new();
        self.running = Some(RunningClone { cancel: cancel.clone(), progress: CloneProgress::default() });
        cx.notify();

        // Git can emit many updates per frame; only the latest pending status is relevant.
        let (report, mut updates) = watch::channel(CloneProgress::default());
        let operation = cx.background_executor().spawn(async move {
            repository::execute(request, &cancel, &|line| {
                if let Some(progress) = CloneProgress::from_line(line) {
                    report.send_replace(progress);
                }
            })
        });
        cx.spawn_in(window, async move |view, cx| {
            while updates.changed().await.is_ok() {
                let progress = updates.borrow_and_update().clone();
                if view
                    .update_in(cx, |form, _, cx| {
                        if let Some(run) = &mut form.running {
                            run.progress = progress;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            let result = operation.await;
            let _ = view.update_in(cx, |form, window, cx| {
                let cancelled = form.running.take().is_some_and(|run| run.cancel.is_cancelled());
                match result {
                    Ok(path) => {
                        if let Some(on_cloned) = form.on_cloned.take() {
                            on_cloned(path, cx);
                        }
                        window.remove_window();
                    }
                    Err(_) if cancelled => form.error = Some(form.texts.clone_cancelled.into()),
                    Err(error) => {
                        let message = error.message;
                        form.https_retry = https_retry.filter(|_| repository::is_ssh_access_error(&message));
                        form.error = Some(message);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.close_recent_urls(cx) {
            window.focus(&self.url.focus_handle(cx), cx);
        } else if let Some(run) = &self.running {
            run.cancel.cancel();
        } else {
            window.remove_window();
        }
    }
}

impl Drop for CloneRepository {
    fn drop(&mut self) {
        if let Some(run) = &self.running {
            run.cancel.cancel();
        }
    }
}

impl Render for CloneRepository {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let texts = self.texts;
        let sources = layout::sources(texts, window, cx);
        let busy = self.running.is_some() || self.browsing;
        let invalid = self.request(cx).err();
        let can_clone = invalid.is_none() && !busy;
        let url_history = match &self.recent_menu {
            Some(menu) if !busy => Adornment::element(menu.clone()),
            Some(_) => Adornment::element(recent_urls::arrow(texts.recent_repo_urls, None)),
            None => Adornment::element(recent_urls::arrow(texts.no_recent_repo_urls, None)),
        };
        let mut form = v_stack()
            .p_4()
            .gap_3()
            .child(layout::row("clone-vcs-label", texts.clone_vcs, None, text("Git")))
            .child(layout::row(
                "clone-url-label",
                texts.clone_url,
                Some(self.url.focus_handle(cx)),
                TextField::new(&self.url, cx)
                    .large()
                    .placeholder("https://github.com/user/repository.git")
                    .suffix(url_history)
                    .full_width(true)
                    .disabled(busy),
            ))
            .child(layout::row(
                "clone-directory-label",
                texts.clone_directory,
                Some(self.directory.focus_handle(cx)),
                h_stack()
                    .items_center()
                    .gap_2()
                    .child(
                        v_stack()
                            .flex_1()
                            .min_w_0()
                            .child(TextField::new(&self.directory, cx).large().full_width(true).disabled(busy)),
                    )
                    .child(
                        Button::new("browse", texts.browse)
                            .large()
                            .disabled(busy)
                            .on_click(cx.listener(|form, _, window, cx| form.browse(window, cx))),
                    ),
            ))
            .child(
                h_stack()
                    .items_center()
                    .gap_2()
                    .pl(px(layout::FIELD_INDENT))
                    .flex_wrap()
                    .child(field("shallow-clone").disabled(busy).child(self.shallow.clone()))
                    .child(
                        h_stack()
                            .items_center()
                            .gap_2()
                            .child(
                                v_stack().w(px(84.)).child(WithFormContext::new(
                                    FormContext::new().name(texts.clone_depth),
                                    TextField::new(&self.depth, cx)
                                        .large()
                                        .placeholder(texts.clone_depth)
                                        .full_width(true)
                                        .disabled(busy || !self.shallow.read(cx).is_checked()),
                                )),
                            )
                            .child(text(texts.commits)),
                    ),
            );
        if let Some(run) = &self.running {
            form = form.child(
                v_stack().pl(px(layout::FIELD_INDENT)).child(run.progress.view(texts.clone_progress, texts.cloning)),
            );
        }
        if let Some(error) = &self.error {
            // The legacy clone feedback uses the small text size and 1.5 line height.
            let theme = cx.theme();
            let mut feedback = v_stack()
                .pl(px(layout::FIELD_INDENT))
                .gap_2()
                .text_size(px(12.))
                .line_height(px(18.))
                .child(v_stack().text_color(theme.danger()).child(error.clone()));
            if !busy && let Some(url) = self.retry_url(cx) {
                feedback = feedback.child(
                    v_stack()
                        .items_start()
                        .gap_2()
                        .child(v_stack().w_full().text_color(theme.fg_muted()).child(texts.ssh_retry_hint))
                        .child(
                            Button::new("clone-with-https", texts.clone_with_https)
                                .small()
                                .disabled(self.request_for_url(url, cx).is_err())
                                .on_click(cx.listener(|form, _, window, cx| form.retry_with_https(window, cx))),
                        ),
                );
            }
            form = form.child(feedback);
        } else if !busy
            && !self.url.read(cx).content().trim().is_empty()
            && let Some(error) = invalid
        {
            form =
                form.child(v_stack().pl(px(layout::FIELD_INDENT)).child(text(self.validation_message(error)).muted()));
        }

        let clone = Button::new("clone", texts.clone_action)
            .large()
            .disabled(!can_clone)
            .on_click(cx.listener(|form, _, window, cx| form.run(window, cx)));
        let cancel = Button::new("cancel", texts.cancel)
            .large()
            .on_click(cx.listener(|form, _, window, cx| form.cancel(window, cx)));
        let buttons = if cfg!(target_os = "macos") { [cancel, clone] } else { [clone, cancel] };
        let main = v_stack()
            .flex_1()
            .min_w_0()
            .child(v_stack().flex_1().min_h_0().child(scroll_area("clone-form-scroll").full_height(true).child(form)))
            .child(h_stack().flex_none().gap_3().px_4().pt_3().pb_4().justify_end().children(buttons));

        v_stack()
            .size_full()
            .bg(cx.theme().surface())
            .key_context("CloneRepository")
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .on_action(cx.listener(|form, _: &CancelClone, window, cx| form.cancel(window, cx)))
            .child(h_stack().size_full().child(sources).child(main))
    }
}

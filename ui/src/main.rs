mod features;
mod platform;
mod workbench;

fn main() {
    let project = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    let texts = platform::text::for_system_locale();

    gpui_platform::application().with_assets(gpuikit::assets()).run(move |cx| {
        gpuikit::init(cx);
        platform::theme::install(cx.window_appearance(), cx);
        cx.set_quit_mode(gpui::QuitMode::LastWindowClosed);
        workbench::open(project, texts, cx);
    });
}

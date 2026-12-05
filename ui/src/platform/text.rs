pub(crate) struct Texts {
    pub welcome: &'static str,
    pub open_folder: &'static str,
    pub open: &'static str,
    pub open_project: &'static str,
    pub opening: &'static str,
    pub cannot_open_project: &'static str,
    pub not_a_folder: &'static str,
    pub close_window: &'static str,
    pub minimize_window: &'static str,
    pub maximize_window: &'static str,
    pub restore_window: &'static str,
}

const EN: Texts = Texts {
    welcome: "Welcome to OpenIDEA",
    open_folder: "Open a folder from disk.",
    open: "Open",
    open_project: "Open Project",
    opening: "Opening…",
    cannot_open_project: "Cannot open project",
    not_a_folder: "Choose a folder.",
    close_window: "Close",
    minimize_window: "Minimize",
    maximize_window: "Maximize",
    restore_window: "Restore",
};

const ZH: Texts = Texts {
    welcome: "欢迎使用 OpenIDEA",
    open_folder: "从磁盘打开文件夹。",
    open: "打开",
    open_project: "打开项目",
    opening: "正在打开…",
    cannot_open_project: "无法打开项目",
    not_a_folder: "请选择文件夹。",
    close_window: "关闭",
    minimize_window: "最小化",
    maximize_window: "最大化",
    restore_window: "还原",
};

pub(crate) fn for_system_locale() -> &'static Texts {
    if sys_locale::get_locale().is_some_and(|locale| locale.split('-').next() == Some("zh")) { &ZH } else { &EN }
}

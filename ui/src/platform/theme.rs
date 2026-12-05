use std::sync::Arc;

use gpui::{App, WindowAppearance, rems};
use gpuikit::theme::{GlobalTheme, Theme, ThemeVariant, parse_hex};

pub(crate) fn install(appearance: WindowAppearance, cx: &mut App) {
    // Islands palette roles from DESIGN.md.
    let mut theme = match appearance {
        WindowAppearance::Light | WindowAppearance::VibrantLight => {
            let mut theme = Theme::new(
                "Islands Light",
                ThemeVariant::Light,
                parse_hex("#000000"),
                parse_hex("#e9eaee"),
                parse_hex("#ffffff"),
                parse_hex("#d1d3d9"),
                parse_hex("#3871e1"),
            );
            theme.fg_muted_color = Some(parse_hex("#6c707e"));
            theme.surface_secondary_color = Some(parse_hex("#f7f8f9"));
            theme
        }
        WindowAppearance::Dark | WindowAppearance::VibrantDark => {
            let mut theme = Theme::new(
                "Islands Dark",
                ThemeVariant::Dark,
                parse_hex("#d1d3d9"),
                parse_hex("#26282c"),
                parse_hex("#191a1c"),
                parse_hex("#40434a"),
                parse_hex("#3871e1"),
            );
            theme.fg_muted_color = Some(parse_hex("#8c8f95"));
            theme.surface_secondary_color = Some(parse_hex("#26282c"));
            theme
        }
    };
    // The legacy full-size field and button height (--h-control).
    theme.controls.large.height = rems(1.75);
    theme.controls.large.radius = rems(0.25);
    theme.danger_color = Some(parse_hex("#c54e58"));
    cx.set_global(GlobalTheme(Arc::new(theme)));
}

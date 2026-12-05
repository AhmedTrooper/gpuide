use gpui::{InteractiveElement, IntoElement, ParentElement, Role, Styled, px};
use gpuikit::a11y::{A11y, Announce};
use gpuikit::elements::{loading_indicator::loading_indicator, progress::progress, typography::text};
use gpuikit::layout::{h_stack, v_stack};

#[derive(Clone, Default)]
pub(super) struct CloneProgress {
    line: String,
    fraction: Option<f32>,
}

impl CloneProgress {
    pub(super) fn from_line(line: String) -> Option<Self> {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        Some(Self { fraction: fraction(line), line: line.to_owned() })
    }

    pub(super) fn view(&self, label: &'static str, pending: &'static str) -> impl IntoElement {
        let indicator = if let Some(value) = self.fraction {
            let percent = f64::from((value * 100.).round());
            v_stack()
                .id("clone-progress")
                .announce(A11y::new(Role::ProgressIndicator).name(label).number_value(percent, 0., 100., 1.))
                .child(progress(value).height(px(4.)))
                .into_any_element()
        } else {
            h_stack()
                .id("clone-progress")
                .announce(A11y::new(Role::Status).name(label))
                .child(loading_indicator())
                .into_any_element()
        };
        let status = if self.line.is_empty() { pending.to_owned() } else { self.line.clone() };

        v_stack().min_w_0().gap(px(6.)).child(indicator).child(text(status).muted().truncate(true))
    }
}

fn fraction(line: &str) -> Option<f32> {
    let digits = line.match_indices('%').find_map(|(end, _)| {
        let count = line.as_bytes()[..end].iter().rev().take(3).take_while(|byte| byte.is_ascii_digit()).count();
        (count > 0).then_some(&line[end - count..end])
    })?;
    let percent = digits.parse::<u8>().ok()?;
    (percent <= 100).then_some(f32::from(percent) / 100.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_percentages_match_the_legacy_clone_feedback() {
        for (line, expected) in [
            ("Receiving objects:  45% (9/20)", Some(0.45)),
            ("Counting objects: 0%", Some(0.)),
            ("Resolving deltas: 100% (1/1)", Some(1.)),
            ("Counting objects: 101%", None),
            ("Progress %: 下载 43%", Some(0.43)),
            ("Cloning into 'repository'...", None),
        ] {
            assert_eq!(fraction(line), expected, "{line}");
        }
        assert!(CloneProgress::from_line(" \r\n".into()).is_none());
        assert_eq!(CloneProgress::from_line("  Counting objects  \n".into()).unwrap().line, "Counting objects");
    }
}

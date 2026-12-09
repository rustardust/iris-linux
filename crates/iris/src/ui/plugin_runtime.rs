//! Inert replacement for the retired `plugin_runtime` module.
//!
//! Plugin annotations, source filters, URL-resolver choices, timelines and
//! viewport overlays contributed by Wasm guests no longer exist. These
//! renderers keep the built-in chrome compiling and simply produce nothing.

use gpui::{AnyElement, App, Div, Entity, Window, div};
use iris_core::locale::UiLocale;
use iris_core::store::ColorLabel;

use super::WindowShell;
use crate::assets::Icon;
use crate::theme::ThemeTokens;

pub(in crate::ui) mod annotations {
    use super::{AnyElement, App, ColorLabel, Entity, ThemeTokens, UiLocale, WindowShell};

    pub(in crate::ui) const COLOR_LABELS: &[Option<ColorLabel>] = &[
        None,
        Some(ColorLabel::Red),
        Some(ColorLabel::Orange),
        Some(ColorLabel::Yellow),
        Some(ColorLabel::Green),
        Some(ColorLabel::Blue),
        Some(ColorLabel::Purple),
        Some(ColorLabel::Gray),
    ];

    pub(in crate::ui) const fn color_label_opt_name(
        locale: UiLocale,
        color: Option<ColorLabel>,
    ) -> &'static str {
        match color {
            None => locale.pick("无", "None"),
            Some(ColorLabel::Red) => locale.pick("红", "Red"),
            Some(ColorLabel::Orange) => locale.pick("橙", "Orange"),
            Some(ColorLabel::Yellow) => locale.pick("黄", "Yellow"),
            Some(ColorLabel::Green) => locale.pick("绿", "Green"),
            Some(ColorLabel::Blue) => locale.pick("蓝", "Blue"),
            Some(ColorLabel::Purple) => locale.pick("紫", "Purple"),
            Some(ColorLabel::Gray) => locale.pick("灰", "Gray"),
        }
    }

    /// Personal annotations are local-only now and rendered elsewhere.
    pub(in crate::ui) fn render_personal_annotations(
        _model: &Entity<WindowShell>,
        _t: ThemeTokens,
        _cx: &App,
    ) -> Option<AnyElement> {
        None
    }
}

pub(in crate::ui) mod sources {
    use super::{App, Div, Entity, WindowShell, div};

    pub(in crate::ui) fn render_source_filters(_model: &Entity<WindowShell>, _cx: &App) -> Div {
        div()
    }

    pub(in crate::ui) fn render_url_resolver_choice(
        _model: &Entity<WindowShell>,
        _cx: &App,
    ) -> Div {
        div()
    }
}

pub(in crate::ui) mod timeline {
    use super::{AnyElement, App, Entity, ThemeTokens, WindowShell};

    #[allow(clippy::too_many_arguments)]
    pub(in crate::ui) fn plugin_timeline_ranges(
        _model: &Entity<WindowShell>,
        _duration: f64,
        _track_top: f32,
        _track_bottom: f32,
        _hit_h: f32,
        _t: ThemeTokens,
        _cx: &App,
    ) -> Vec<AnyElement> {
        Vec::new()
    }
}

pub(in crate::ui) mod overlay {
    use super::{AnyElement, App, Entity, Window, WindowShell};

    pub(in crate::ui) fn render_timed_overlay(
        _model: &Entity<WindowShell>,
        _window: &Window,
        _cx: &App,
    ) -> Vec<AnyElement> {
        Vec::new()
    }
}

/// Maps a plugin-declared icon name onto a built-in icon (plugin sources are gone).
pub(in crate::ui) fn source_icon_for_name(name: Option<&str>) -> Icon {
    match name.map(str::trim) {
        Some(n) if n.eq_ignore_ascii_case("globe") || n.eq_ignore_ascii_case("server") => {
            Icon::Globe
        }
        Some(n) if n.eq_ignore_ascii_case("folder") || n.eq_ignore_ascii_case("cloud") => {
            Icon::Folder
        }
        _ => Icon::Puzzle,
    }
}

//! Inert replacement for the retired `plugin_ui` module.
//!
//! The Wasm plugin workbench (sidebar panels, status badges, declarative modals,
//! overlay HUDs, inline SVG cache) has been removed. What remains here are the
//! small window-state fields and pure layout helpers the surrounding built-in
//! chrome still uses, plus renderers that contribute nothing.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Div, Entity, Pixels, Rgba, SharedString, Styled, Svg, Window,
    div, px, svg,
};
use iris_api::Color;

use super::WindowShell;
use crate::theme::{ThemeTokens, parse_hex_rgba};

pub(in crate::ui) const MAX_VISIBLE_STATUS_BADGES: usize = 2;

/// Window-local state that used to be owned by the plugin workbench.
#[derive(Default)]
pub(in crate::ui) struct PluginUiState {
    pub(in crate::ui) browse_timeout: Option<gpui::Task<()>>,
    pub(in crate::ui) resolve_timeout: Option<gpui::Task<()>>,
    pub(in crate::ui) thumbnails: ThumbnailCache,
    pub(in crate::ui) active_slider_drag: Option<String>,
    pub(in crate::ui) status_overflow_anchor: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(in crate::ui) overflow_from_status: bool,
}

/// Placeholder for the deleted remote thumbnail cache.
#[derive(Default)]
pub(in crate::ui) struct ThumbnailCache;

impl ThumbnailCache {
    pub(in crate::ui) const fn reset(&mut self) {}
}

pub(in crate::ui) mod overlay {
    use super::{AnyElement, App, Color, Entity, Rgba, ThemeTokens, WindowShell, parse_hex_rgba};

    pub(in crate::ui) fn resolve_overlay_color(
        color: &Color,
        opacity: f32,
        t: ThemeTokens,
    ) -> Rgba {
        let mut c = match color {
            Color::White => t.text,
            Color::Muted => t.text_muted,
            Color::Dim => t.text_dim,
            Color::Dark => t.window_bg,
            Color::Accent => t.accent,
            Color::Hex(hex) => parse_hex_rgba(hex).unwrap_or(t.accent),
        };
        let op = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            0.6
        };
        c.a = (c.a * op).clamp(0.0, 1.0);
        c
    }

    /// No plugin HUD nodes remain.
    pub(in crate::ui) fn render_plugin_overlay(
        _model: &Entity<WindowShell>,
        _cx: &App,
    ) -> Vec<AnyElement> {
        Vec::new()
    }
}

pub(in crate::ui) fn visible_status_badge_limit(norm_width: f32) -> usize {
    let w = if norm_width.is_finite() {
        norm_width.max(0.)
    } else {
        0.
    };
    if w >= 1280. {
        6
    } else if w >= 1120. {
        5
    } else if w >= 960. {
        4
    } else if w >= 820. {
        3
    } else {
        MAX_VISIBLE_STATUS_BADGES
    }
}

pub(in crate::ui) fn visible_toolbar_limit(norm_width: f32) -> usize {
    let w = if norm_width.is_finite() {
        norm_width.max(0.)
    } else {
        0.
    };
    if w >= 1120. {
        12
    } else if w >= 760. {
        8
    } else {
        4
    }
}

pub(in crate::ui) fn plugin_icon_svg(path: SharedString, size: f32, color: Rgba) -> Svg {
    svg()
        .path(path)
        .size(px(size))
        .flex_none()
        .text_color(color)
}

/// No plugin status badges remain.
pub(in crate::ui) fn render_plugin_status_slot(
    _model: &Entity<WindowShell>,
    _cx: &App,
) -> Option<AnyElement> {
    None
}

/// The Plugins sidebar tab renders nothing.
pub(in crate::ui) fn render_plugin_sidebar(
    _model: &Entity<WindowShell>,
    _window: &Window,
    _cx: &mut Context<super::IrisWindow>,
) -> Div {
    div()
}

//! Centralized bilingual (`zh-Hans` / `en`) copy for Settings -> Plugins
//! (installed list, plugin detail, GitHub updates, diagnostics, directory, audit) and Shortcuts.

use iris_core::locale::UiLocale;

use crate::ui::state::PluginsView;

/// Notice shown on the retired Settings -> Plugins tab.
pub(in crate::ui) fn plugins_removed_notice(loc: UiLocale) -> &'static str {
    loc.pick(
        "插件系统已从本版本中移除。",
        "The plugin system has been removed from this build.",
    )
}

/// Bilingual filter tokens for plugin shortcut rows.
pub(in crate::ui) const PLUGIN_SHORTCUT_KEYWORDS: &str = "plugin 插件";

// ── Plugins tab ───────────────────────────────────────────────────────────────

pub(in crate::ui) const fn plugins_view_label(loc: UiLocale, view: PluginsView) -> &'static str {
    match view {
        PluginsView::Installed => loc.pick("已安装", "Installed"),
        PluginsView::Discover => loc.pick("发现", "Discover"),
        PluginsView::Permissions => loc.pick("权限", "Permissions"),
    }
}

// ── Plugin GitHub provenance row ──────────────────────────────────────────────

// ── Plugin Diagnostics drawer ─────────────────────────────────────────────────

// ── Shortcuts tab ─────────────────────────────────────────────────────────────

pub(in crate::ui) const fn shortcut_scope_label(
    loc: UiLocale,
    has_v: bool,
    has_a: bool,
    has_i: bool,
    is_viewport: bool,
) -> &'static str {
    match (has_v, has_a, has_i) {
        (true, false, true) => loc.pick("视频/看图", "Video/Photo"),
        (true, true, false) => loc.pick("视频/音频", "Video/Audio"),
        (true, false, false) => loc.pick("视频", "Video"),
        (false, false, true) => loc.pick("看图", "Photo"),
        _ if is_viewport => loc.pick("视口", "Viewport"),
        _ => loc.pick("全局", "Global"),
    }
}

pub(in crate::ui) fn shortcut_conflict_msg(loc: UiLocale, display: &str, other: &str) -> String {
    match loc {
        UiLocale::ZhHans => format!("无法绑定 {display}：与「{other}」冲突"),
        UiLocale::En => format!("Cannot bind {display}: conflicts with \"{other}\""),
    }
}

pub(in crate::ui) fn shortcut_bound_toast(loc: UiLocale, display: &str) -> String {
    match loc {
        UiLocale::ZhHans => format!("已绑定快捷键 · {display}"),
        UiLocale::En => format!("Shortcut bound · {display}"),
    }
}

pub(in crate::ui) const fn reset_all_shortcuts_btn(loc: UiLocale) -> &'static str {
    loc.pick("全部恢复默认", "Reset All")
}

pub(in crate::ui) const fn reset_all_shortcuts_toast(loc: UiLocale) -> &'static str {
    loc.pick(
        "已将全部快捷键恢复为当前方案默认值",
        "Reset all shortcuts to scheme defaults",
    )
}

pub(in crate::ui) const fn shortcuts_heading(loc: UiLocale) -> &'static str {
    loc.pick(
        "快捷键方案与自定义录制",
        "Keymap Schemes & Custom Recording",
    )
}

pub(in crate::ui) const fn keymap_exported_toast(loc: UiLocale) -> &'static str {
    loc.pick(
        "已复制快捷键方案 JSON 到剪贴板",
        "Copied keymap JSON to clipboard",
    )
}

pub(in crate::ui) fn keymap_imported_toast(loc: UiLocale, count: usize) -> String {
    match loc {
        UiLocale::ZhHans => format!("已导入快捷键方案（{count} 项自定义覆盖）"),
        UiLocale::En => format!("Imported keymap ({count} custom override(s))"),
    }
}

pub(in crate::ui) fn keymap_scheme_switched_toast(loc: UiLocale, name: &str) -> String {
    match loc {
        UiLocale::ZhHans => format!("已切换快捷键方案 · {name}"),
        UiLocale::En => format!("Keymap scheme · {name}"),
    }
}

pub(in crate::ui) fn recording_banner_text(loc: UiLocale, label: &str) -> String {
    match loc {
        UiLocale::ZhHans => {
            format!("正在录制「{label}」：请直接按下目标按键或组合键，按 Esc 取消")
        }
        UiLocale::En => format!("Recording \"{label}\": press a key or combo, or Esc to cancel"),
    }
}

pub(in crate::ui) const fn unbind_btn(loc: UiLocale) -> &'static str {
    loc.pick("解绑", "Unbind")
}

pub(in crate::ui) const fn reset_btn(loc: UiLocale) -> &'static str {
    loc.pick("重置", "Reset")
}

pub(in crate::ui) const fn unbound_shortcut_toast(loc: UiLocale) -> &'static str {
    loc.pick("已解绑该快捷键", "Unbound shortcut")
}

pub(in crate::ui) const fn override_conflict_btn(loc: UiLocale) -> &'static str {
    loc.pick("覆盖原绑定", "Override Existing")
}

pub(in crate::ui) fn overrode_shortcut_toast(loc: UiLocale, display: &str) -> String {
    match loc {
        UiLocale::ZhHans => format!("已覆盖并绑定 · {display}"),
        UiLocale::En => format!("Overrode & bound · {display}"),
    }
}

pub(in crate::ui) const fn locate_conflict_btn(loc: UiLocale) -> &'static str {
    loc.pick("定位冲突项", "Locate Conflict")
}

pub(in crate::ui) const fn dismiss_btn(loc: UiLocale) -> &'static str {
    loc.pick("知道了", "Dismiss")
}

pub(in crate::ui) const fn shortcut_filter_placeholder(
    loc: UiLocale,
    is_macos: bool,
) -> &'static str {
    if is_macos {
        loc.pick(
            "搜索动作名称、英文 ID、拼音首字母或按键（如 sub / loop / ⌘P）…",
            "Filter by action name, ID, or key (e.g. sub / loop / ⌘P)…",
        )
    } else {
        loc.pick(
            "搜索动作名称、英文 ID、拼音首字母或按键（如 sub / loop / Ctrl+P）…",
            "Filter by action name, ID, or key (e.g. sub / loop / Ctrl+P)…",
        )
    }
}

pub(in crate::ui) const fn shortcut_filter_all(loc: UiLocale) -> &'static str {
    loc.pick("全部", "All")
}

pub(in crate::ui) fn shortcut_filter_modified(loc: UiLocale, count: usize) -> String {
    if count == 0 {
        loc.pick("已修改", "Modified").to_owned()
    } else {
        match loc {
            UiLocale::ZhHans => format!("已修改 ({count})"),
            UiLocale::En => format!("Modified ({count})"),
        }
    }
}

pub(in crate::ui) const fn shortcut_no_matches(loc: UiLocale) -> &'static str {
    loc.pick("没有匹配的快捷键项", "No matching shortcuts")
}

pub(in crate::ui) const fn plugin_shortcuts_section(loc: UiLocale) -> &'static str {
    loc.pick("启用插件命令快捷键", "Enabled Plugin Command Shortcuts")
}

pub(in crate::ui) const fn plugin_badge(loc: UiLocale) -> &'static str {
    loc.pick("插件", "Plugin")
}

pub(in crate::ui) const fn press_combo_placeholder(loc: UiLocale) -> &'static str {
    loc.pick("按下组合键…", "Press keys…")
}

pub(in crate::ui) const fn unbound_label(loc: UiLocale) -> &'static str {
    loc.pick("未绑定", "Unbound")
}

// ── Plugin capability audit & community directory ─────────────────────────────

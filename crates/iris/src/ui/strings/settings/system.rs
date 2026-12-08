//! Bilingual (`zh-Hans` / `en`) copy for General -> File Associations section.

use iris_core::locale::UiLocale;

// ── File Associations section ─────────────────────────────────────────────────

pub(in crate::ui) const fn file_assoc_section_title(loc: UiLocale) -> &'static str {
    loc.pick("文件关联与默认播放器", "File Associations & Default Player")
}

pub(in crate::ui) const fn file_assoc_win_row_title(loc: UiLocale) -> &'static str {
    loc.pick("系统文件关联", "System File Associations")
}

pub(in crate::ui) const fn file_assoc_registered_badge(loc: UiLocale) -> &'static str {
    loc.pick("已注册", "Registered")
}

pub(in crate::ui) fn file_assoc_registered_desc(loc: UiLocale, ext_count: usize) -> String {
    match loc {
        UiLocale::ZhHans => format!(
            "当前程序已向当前用户注册全部 {ext_count} 种音视频与图片格式，可在 Windows「默认应用」中将 Iris 设为默认播放器"
        ),
        UiLocale::En => format!(
            "Registered all {ext_count} video, audio, and photo formats for this user. Set Iris as default in Windows Default Apps."
        ),
    }
}

pub(in crate::ui) const fn file_assoc_other_path_badge(loc: UiLocale) -> &'static str {
    loc.pick("指向其他位置", "Other Location")
}

pub(in crate::ui) const fn file_assoc_other_path_desc(loc: UiLocale) -> &'static str {
    loc.pick(
        "当前系统文件关联指向其他目录的 Iris 程序，点击下方按钮可更新为当前程序并打开默认应用设置",
        "Current file associations point to another Iris executable. Click below to update to this build and open Default Apps.",
    )
}

pub(in crate::ui) const fn file_assoc_unregistered_badge(loc: UiLocale) -> &'static str {
    loc.pick("未注册", "Not Registered")
}

pub(in crate::ui) fn file_assoc_unregistered_desc(loc: UiLocale, ext_count: usize) -> String {
    match loc {
        UiLocale::ZhHans => format!(
            "尚未写入当前用户（HKCU）文件关联；支持全部 {ext_count} 种音视频与图片格式，无需管理员权限"
        ),
        UiLocale::En => format!(
            "Per-user (HKCU) file associations are not registered yet. Supports {ext_count} media formats with no admin rights required."
        ),
    }
}

pub(in crate::ui) const fn file_assoc_register_open_btn(loc: UiLocale) -> &'static str {
    loc.pick(
        "注册文件关联并打开默认应用设置",
        "Register & Open Default Apps",
    )
}

pub(in crate::ui) const fn file_assoc_unregister_btn(loc: UiLocale) -> &'static str {
    loc.pick("移除文件关联", "Remove Associations")
}

pub(in crate::ui) const fn file_assoc_register_ok_toast(loc: UiLocale) -> &'static str {
    loc.pick(
        "已注册文件关联，请在系统默认应用中将 Iris 设为默认播放器",
        "Registered file associations. Choose Iris in Default Apps.",
    )
}

pub(in crate::ui) fn file_assoc_open_default_err_toast(
    loc: UiLocale,
    err: impl std::fmt::Display,
) -> String {
    match loc {
        UiLocale::ZhHans => format!("已注册文件关联，但未能打开系统默认应用设置 · {err}"),
        UiLocale::En => format!("Registered associations, but failed to open Default Apps · {err}"),
    }
}

pub(in crate::ui) fn file_assoc_register_err_toast(
    loc: UiLocale,
    err: impl std::fmt::Display,
) -> String {
    match loc {
        UiLocale::ZhHans => format!("注册文件关联失败 · {err}"),
        UiLocale::En => format!("Failed to register file associations · {err}"),
    }
}

pub(in crate::ui) const fn file_assoc_unregister_ok_toast(loc: UiLocale) -> &'static str {
    loc.pick("已移除文件关联", "Removed file associations")
}

pub(in crate::ui) fn file_assoc_unregister_err_toast(
    loc: UiLocale,
    err: impl std::fmt::Display,
) -> String {
    match loc {
        UiLocale::ZhHans => format!("移除文件关联失败 · {err}"),
        UiLocale::En => format!("Failed to remove file associations · {err}"),
    }
}

pub(in crate::ui) const fn file_assoc_macos_row_title(loc: UiLocale) -> &'static str {
    loc.pick("系统默认打开方式", "System Default Handler")
}

pub(in crate::ui) const fn file_assoc_macos_badge(loc: UiLocale) -> &'static str {
    loc.pick("系统管理", "System Managed")
}

pub(in crate::ui) fn file_assoc_macos_desc(loc: UiLocale, ext_count: usize) -> String {
    match loc {
        UiLocale::ZhHans => format!(
            "Iris 应用包已声明 {ext_count} 种音视频与图片格式支持，macOS 由系统访达统一管理默认应用："
        ),
        UiLocale::En => format!(
            "The Iris app bundle declares {ext_count} video, audio, and photo formats. macOS manages default apps in Finder:"
        ),
    }
}

pub(in crate::ui) const fn file_assoc_macos_guidance(loc: UiLocale) -> &'static str {
    loc.pick(
        "访达 → 文件右键显示简介 → 打开方式选择 Iris → 全部更改",
        "Finder → Right-click file → Get Info → Open with: Iris → Change All",
    )
}

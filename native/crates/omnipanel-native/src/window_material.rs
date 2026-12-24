//! 窗口材质服务：仅负责 Windows DWM / 经典模糊材质，不参与主题配色。
//!
//! 优先 Win11 Acrylic（`DWMSBT_TRANSIENTWINDOW`），回退 Mica、经典
//! `SetWindowCompositionAttribute` 模糊，最终不用 DWM 材质时保持不透明标准外观。
//! 暗色标题栏、圆角与细边框随主题同步；全部调用做失败降级，不 panic。

use std::ffi::c_void;
use std::sync::Mutex;

use gpui_kit::Rgba;
use omnipanel_ui::tokens::{self, MaterialMode, ThemeVariant};

type Hwnd = isize;
type Bool = i32;
type Dword = u32;
type Hresult = i32;

const DWMWA_USE_IMMERSIVE_DARK_MODE: Dword = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: Dword = 33;
const DWMWA_BORDER_COLOR: Dword = 34;
const DWMWA_SYSTEMBACKDROP_TYPE: Dword = 38;

const DWMWCP_ROUND: Dword = 2;
const DWMSBT_NONE: Dword = 1;
const DWMSBT_MAINWINDOW: Dword = 2;
const DWMSBT_TRANSIENTWINDOW: Dword = 3;

const WCA_ACCENT_POLICY: i32 = 19;
const ACCENT_DISABLED: i32 = 0;
const ACCENT_ENABLE_ACRYLICBLURBEHIND: i32 = 4;
const ACCENT_FLAG: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackdropKind {
    Pending,
    Opaque,
    Acrylic,
    Mica,
    LegacyAcrylic,
    Unsupported,
}

impl BackdropKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Opaque => "opaque",
            Self::Acrylic => "acrylic",
            Self::Mica => "mica",
            Self::LegacyAcrylic => "legacy-acrylic",
            Self::Unsupported => "unsupported",
        }
    }

    pub fn is_native_blur(self) -> bool {
        matches!(self, Self::Acrylic | Self::Mica | Self::LegacyAcrylic)
    }
}

#[repr(C)]
struct AccentPolicy {
    accent_state: i32,
    accent_flags: i32,
    gradient_color: u32,
    animation_id: i32,
}

#[repr(C)]
struct WindowCompositionAttributeData {
    attribute: i32,
    data: *mut c_void,
    size_of_data: usize,
}

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(Hwnd, *mut WindowCompositionAttributeData) -> Bool;

#[link(name = "user32")]
unsafe extern "system" {
    fn FindWindowW(class_name: *const u16, window_name: *const u16) -> Hwnd;
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: Hwnd,
        attribute: Dword,
        value: *const c_void,
        size: Dword,
    ) -> Hresult;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(module_name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, proc_name: *const u8) -> *const c_void;
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn colorref(color: Rgba) -> u32 {
    let r = (color.r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (color.g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (color.b.clamp(0.0, 1.0) * 255.0).round() as u32;
    (b << 16) | (g << 8) | r
}

fn legacy_gradient_color(theme: ThemeVariant) -> u32 {
    // AABBGGRR：浅色用偏冷浅白 tint，深色用暗色 tint。
    match theme {
        ThemeVariant::Light => 0xc8f6f6f9,
        ThemeVariant::Dark => 0xb8181616,
    }
}

fn set_dwm(hwnd: Hwnd, attribute: Dword, value: &[u8]) -> Result<(), Hresult> {
    // SAFETY: value 指向本栈帧内有效字节；DWM 只按 size 读取。
    let result = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            attribute,
            value.as_ptr() as *const c_void,
            value.len() as Dword,
        )
    };
    if result >= 0 {
        Ok(())
    } else {
        Err(result)
    }
}

fn set_window_composition_attribute() -> Option<SetWindowCompositionAttributeFn> {
    let module = unsafe { GetModuleHandleW(std::ptr::null()) };
    if module.is_null() {
        return None;
    }
    let proc = unsafe { GetProcAddress(module, b"SetWindowCompositionAttribute\0".as_ptr()) };
    if proc.is_null() {
        None
    } else {
        // SAFETY: 符号由 user32 按 Win32 约定导出，签名与 WCA 调用一致。
        Some(unsafe { std::mem::transmute(proc) })
    }
}

fn set_legacy_accent(hwnd: Hwnd, state: i32, gradient_color: u32) -> bool {
    let Some(func) = set_window_composition_attribute() else {
        return false;
    };
    let mut policy = AccentPolicy {
        accent_state: state,
        accent_flags: ACCENT_FLAG,
        gradient_color,
        animation_id: 0,
    };
    let mut data = WindowCompositionAttributeData {
        attribute: WCA_ACCENT_POLICY,
        data: &mut policy as *mut AccentPolicy as *mut c_void,
        size_of_data: std::mem::size_of::<AccentPolicy>(),
    };
    // SAFETY: data/policy 均在本栈帧内且结构布局为 Win32 WCA 约定。
    unsafe { func(hwnd, &mut data) != 0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AppliedState {
    hwnd: Hwnd,
    theme: ThemeVariant,
    material: MaterialMode,
    kind: BackdropKind,
}

static LAST: Mutex<Option<AppliedState>> = Mutex::new(None);

/// 主题或用户设置切换后强制下一帧重新应用。
pub fn invalidate() {
    if let Ok(mut last) = LAST.lock() {
        *last = None;
    }
}

/// 每帧调用：参数未变时无系统调用；HWND 尚未创建时返回 `Unsupported` 并等待重试。
pub fn sync(title: &str, theme: ThemeVariant, material: MaterialMode) -> BackdropKind {
    let wide_title = wide(title);
    // SAFETY: 传入以 NUL 结尾的 UTF-16 字符串。
    let hwnd = unsafe { FindWindowW(std::ptr::null(), wide_title.as_ptr()) };
    if hwnd == 0 {
        return BackdropKind::Pending;
    }
    if let Ok(last) = LAST.lock() {
        if let Some(state) = *last {
            if state.hwnd == hwnd && state.theme == theme && state.material == material {
                return state.kind;
            }
        }
    }
    let kind = apply(hwnd, theme, material);
    if let Ok(mut last) = LAST.lock() {
        *last = Some(AppliedState {
            hwnd,
            theme,
            material,
            kind,
        });
    }
    kind
}

fn apply(hwnd: Hwnd, theme: ThemeVariant, material: MaterialMode) -> BackdropKind {
    let dark: Bool = i32::from(theme == ThemeVariant::Dark);
    let dark_ok = set_dwm(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark.to_ne_bytes(),
    )
    .is_ok();
    let corner: Dword = DWMWCP_ROUND;
    let corner_ok =
        set_dwm(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner.to_ne_bytes()).is_ok();
    let border_color = colorref(tokens::border());
    let border_ok =
        set_dwm(hwnd, DWMWA_BORDER_COLOR, &border_color.to_ne_bytes()).is_ok();

    let kind = if material == MaterialMode::Opaque {
        let none: Dword = DWMSBT_NONE;
        let _ = set_dwm(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &none.to_ne_bytes());
        let _ = set_legacy_accent(hwnd, ACCENT_DISABLED, 0);
        BackdropKind::Opaque
    } else {
        let acrylic: Dword = DWMSBT_TRANSIENTWINDOW;
        if set_dwm(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &acrylic.to_ne_bytes()).is_ok() {
            BackdropKind::Acrylic
        } else {
            let mica: Dword = DWMSBT_MAINWINDOW;
            if set_dwm(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &mica.to_ne_bytes()).is_ok() {
                BackdropKind::Mica
            } else if set_legacy_accent(
                hwnd,
                ACCENT_ENABLE_ACRYLICBLURBEHIND,
                legacy_gradient_color(theme),
            ) {
                BackdropKind::LegacyAcrylic
            } else {
                BackdropKind::Unsupported
            }
        }
    };
    eprintln!(
        "[native-material] hwnd={hwnd:#x} theme={} requested={} applied={} dark_ok={dark_ok} corner_round={corner_ok} border_ok={border_ok}",
        theme.as_str(),
        material.as_str(),
        kind.as_str(),
    );
    kind
}

#[cfg(test)]
mod tests {
    use super::colorref;
    use gpui_kit::rgb;

    #[test]
    fn colorref_is_bbggrr() {
        assert_eq!(colorref(rgb(0x112233)), 0x00332211);
    }
}
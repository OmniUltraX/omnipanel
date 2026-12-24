//! Maximize/restore semantics at the application boundary, not a GPUI patch.
//! Windows GPUI zoom() only maximizes. Linux GPUI zoom() already toggles.
use gpui_kit::Window;

pub(crate) fn toggle(window: &Window) -> anyhow::Result<()> {
    #[cfg(target_os = "windows")]
    {
        let mut target = windows::Target::resolve(window)?;
        toggle_windows(&mut target)
    }
    #[cfg(not(target_os = "windows"))]
    {
        window.zoom_window();
        Ok(())
    }
}

#[cfg(any(target_os = "windows", test))]
trait WindowsZoomTarget {
    fn is_maximized(&self) -> bool;
    fn gpui_maximize(&mut self);
    fn restore(&mut self) -> anyhow::Result<()>;
}

/// Both the actual Windows callback and the routed-button regression call this.
#[cfg(any(target_os = "windows", test))]
fn toggle_windows(target: &mut impl WindowsZoomTarget) -> anyhow::Result<()> {
    if target.is_maximized() {
        target.restore()
    } else {
        target.gpui_maximize();
        Ok(())
    }
}

#[cfg(any(target_os = "windows", test))]
#[derive(Debug)]
struct Candidate {
    hwnd: isize,
    process: u32,
    thread: u32,
    title: String,
    class: String,
}

/// Fail closed if an HWND cannot be uniquely attributed to this GPUI window.
/// Never use foreground/active-window guessing, PID-wide first-match or messages.
#[cfg(any(target_os = "windows", test))]
fn unique_window(
    candidates: &[Candidate],
    process: u32,
    thread: u32,
    title: &str,
) -> anyhow::Result<isize> {
    let mut matches = candidates.iter().filter(|w| {
        w.hwnd != 0
            && w.process == process
            && w.thread == thread
            && w.title == title
            && w.class == "Zed::Window"
    });
    let found = matches
        .next()
        .ok_or_else(|| anyhow::anyhow!("no matching GPUI HWND on owner UI thread"))?;
    anyhow::ensure!(
        matches.next().is_none(),
        "ambiguous GPUI HWNDs on owner UI thread; refusing restore"
    );
    Ok(found.hwnd)
}

#[cfg(target_os = "windows")]
mod windows {
    use super::*;
    use std::ffi::c_void;
    type Hwnd = *mut c_void;
    const SW_RESTORE: i32 = 9;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumThreadWindows(
            thread: u32,
            callback: unsafe extern "system" fn(Hwnd, isize) -> i32,
            data: isize,
        ) -> i32;
        fn GetWindowThreadProcessId(hwnd: Hwnd, process: *mut u32) -> u32;
        fn GetWindowTextLengthW(hwnd: Hwnd) -> i32;
        fn GetWindowTextW(hwnd: Hwnd, text: *mut u16, count: i32) -> i32;
        fn GetClassNameW(hwnd: Hwnd, class: *mut u16, count: i32) -> i32;
        fn IsZoomed(hwnd: Hwnd) -> i32;
        fn ShowWindowAsync(hwnd: Hwnd, command: i32) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcessId() -> u32;
        fn GetCurrentThreadId() -> u32;
    }
    unsafe extern "system" fn collect(hwnd: Hwnd, data: isize) -> i32 {
        // EnumThreadWindows is synchronous. `data` points to the caller's live Vec.
        let candidates = unsafe { &mut *(data as *mut Vec<Candidate>) };
        let length = unsafe { GetWindowTextLengthW(hwnd) };
        if !(1..=4096).contains(&length) {
            return 1;
        }
        let mut title = vec![0u16; length as usize + 1];
        let n = unsafe { GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32) };
        let mut class = [0u16; 256];
        let c = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
        if n <= 0 || c <= 0 {
            return 1;
        }
        let mut process = 0;
        let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut process) };
        candidates.push(Candidate {
            hwnd: hwnd as isize,
            process,
            thread,
            title: String::from_utf16_lossy(&title[..n as usize]),
            class: String::from_utf16_lossy(&class[..c as usize]),
        });
        1
    }
    pub(super) struct Target<'a> {
        hwnd: Hwnd,
        window: &'a Window,
        process: u32,
        thread: u32,
    }
    impl<'a> Target<'a> {
        pub(super) fn resolve(window: &'a Window) -> anyhow::Result<Self> {
            let process = unsafe { GetCurrentProcessId() };
            let thread = unsafe { GetCurrentThreadId() };
            let mut candidates: Vec<Candidate> = Vec::new();
            unsafe { EnumThreadWindows(thread, collect, &mut candidates as *mut _ as isize) };
            // GPUI's raw-handle trait is not re-exported by our pinned Kit, and
            // Window exposes no restore API. Scope this tiny native fallback to
            // this process + current GPUI UI thread + exact WindowOptions title + pinned class.
            // get_title()/window_title() in this pinned GPUI is macOS-only.
            // Ambiguous future same-title windows fail closed, never target another.
            let hwnd =
                unique_window(&candidates, process, thread, crate::titlebar::WINDOW_TITLE)? as Hwnd;
            Ok(Self {
                hwnd,
                window,
                process,
                thread,
            })
        }
        fn check_owner(&self) -> anyhow::Result<()> {
            let mut process = 0;
            let thread = unsafe { GetWindowThreadProcessId(self.hwnd, &mut process) };
            anyhow::ensure!(
                process == self.process && thread == self.thread,
                "GPUI HWND owner changed; refusing restore"
            );
            Ok(())
        }
    }
    impl WindowsZoomTarget for Target<'_> {
        fn is_maximized(&self) -> bool {
            unsafe { IsZoomed(self.hwnd) != 0 }
        }
        fn gpui_maximize(&mut self) {
            eprintln!(
                "[native-window-zoom] route=GpuiMaximize hwnd={:?}",
                self.hwnd
            );
            self.window.zoom_window();
        }
        fn restore(&mut self) -> anyhow::Result<()> {
            self.check_owner()?;
            eprintln!(
                "[native-window-zoom] route=WindowsRestore hwnd={:?} owner_pid={} owner_thread={}",
                self.hwnd, self.process, self.thread
            );
            // SW_RESTORE preserves the OS normal-position rectangle. No resize,
            // activation, SendInput, window messages or other application HWND.
            anyhow::ensure!(
                unsafe { ShowWindowAsync(self.hwnd, SW_RESTORE) } != 0,
                "ShowWindowAsync(SW_RESTORE) was not queued"
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit as gpui;
    use std::{cell::RefCell, rc::Rc};
    #[derive(Default)]
    struct Fake {
        maximized: bool,
        calls: Vec<&'static str>,
    }
    impl WindowsZoomTarget for Fake {
        fn is_maximized(&self) -> bool {
            self.maximized
        }
        fn gpui_maximize(&mut self) {
            self.calls.push("gpui-maximize");
            self.maximized = true;
        }
        fn restore(&mut self) -> anyhow::Result<()> {
            self.calls.push("windows-restore");
            self.maximized = false;
            Ok(())
        }
    }
    fn candidate(hwnd: isize, process: u32, thread: u32, title: &str) -> Candidate {
        Candidate {
            hwnd,
            process,
            thread,
            title: title.into(),
            class: "Zed::Window".into(),
        }
    }
    #[test]
    fn owner_lookup_never_uses_foreign_process_thread_helper_or_ambiguous_window() {
        let mut windows = vec![
            candidate(1, 99, 8, "OmniPanel Native"),
            candidate(2, 7, 66, "OmniPanel Native"),
            candidate(3, 7, 8, "helper"),
            candidate(4, 7, 8, "OmniPanel Native"),
        ];
        assert_eq!(
            unique_window(&windows, 7, 8, "OmniPanel Native").unwrap(),
            4
        );
        windows.push(candidate(5, 7, 8, "OmniPanel Native"));
        assert!(unique_window(&windows, 7, 8, "OmniPanel Native").is_err());
        windows.pop();
        windows[3].class = "OtherApp".into();
        assert!(unique_window(&windows, 7, 8, "OmniPanel Native").is_err());
    }
    struct RoutedButton {
        target: Rc<RefCell<Fake>>,
    }
    impl gpui_kit::Render for RoutedButton {
        fn render(
            &mut self,
            _: &mut Window,
            cx: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            let target = self.target.clone();
            let max = self.target.borrow().maximized;
            crate::titlebar::controls(
                max,
                true,
                true,
                Rc::new(move |action, _, cx| {
                    assert_eq!(action, crate::titlebar::WindowAction::ToggleMaximize);
                    toggle_windows(&mut *target.borrow_mut()).unwrap();
                    cx.refresh_windows();
                }),
                cx,
            )
        }
    }

    #[gpui::test]
    fn actual_caption_button_routes_two_windows_maximize_restore_cycles(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        let target = Rc::new(RefCell::new(Fake::default()));
        let (_, cx) = cx.add_window_view({
            let target = target.clone();
            move |_, _| RoutedButton { target }
        });
        for expected in [true, false, true, false] {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let button = cx.debug_bounds("window-maximize").unwrap();
            cx.simulate_click(button.center(), gpui_kit::Modifiers::default());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(target.borrow().maximized, expected);
        }
        assert_eq!(
            target.borrow().calls,
            [
                "gpui-maximize",
                "windows-restore",
                "gpui-maximize",
                "windows-restore"
            ]
        );
    }
}

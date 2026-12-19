use eframe::CreationContext;

#[derive(Debug)]
pub struct EmbeddedWindowIcon;

impl EmbeddedWindowIcon {
    /// Apply the executable's embedded `main_icon` PE resource to both `ICON_BIG`
    /// and `ICON_SMALL` before the first `eframe` frame becomes visible.
    ///
    /// # Errors
    /// Returns an error if the native Win32 handle or embedded icon resource cannot be loaded.
    #[cfg(windows)]
    pub fn apply(cc: &CreationContext<'_>) -> eyre::Result<()> {
        use core::ffi::c_void;
        use raw_window_handle::HasWindowHandle;
        use raw_window_handle::RawWindowHandle;
        use windows::Win32::Foundation::HINSTANCE;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Foundation::LPARAM;
        use windows::Win32::Foundation::WPARAM;
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics;
        use windows::Win32::UI::WindowsAndMessaging::ICON_BIG;
        use windows::Win32::UI::WindowsAndMessaging::ICON_SMALL;
        use windows::Win32::UI::WindowsAndMessaging::IMAGE_ICON;
        use windows::Win32::UI::WindowsAndMessaging::LR_SHARED;
        use windows::Win32::UI::WindowsAndMessaging::LoadImageW;
        use windows::Win32::UI::WindowsAndMessaging::SM_CXICON;
        use windows::Win32::UI::WindowsAndMessaging::SM_CXSMICON;
        use windows::Win32::UI::WindowsAndMessaging::SM_CYICON;
        use windows::Win32::UI::WindowsAndMessaging::SM_CYSMICON;
        use windows::Win32::UI::WindowsAndMessaging::SYSTEM_METRICS_INDEX;
        use windows::Win32::UI::WindowsAndMessaging::SendMessageW;
        use windows::Win32::UI::WindowsAndMessaging::WM_SETICON;
        use windows::core::w;

        let RawWindowHandle::Win32(window) = cc.window_handle()?.as_raw() else {
            eyre::bail!("expected a Win32 window handle");
        };
        let hwnd = HWND(window.hwnd.get() as *mut c_void);

        // SAFETY: Passing None retrieves the handle for the current executable module.
        let module = unsafe { GetModuleHandleW(None) }?;
        let instance = HINSTANCE::from(module);

        let load_metric = |cx_metric: SYSTEM_METRICS_INDEX, cy_metric: SYSTEM_METRICS_INDEX| {
            // SAFETY: GetSystemMetrics reads immutable Win32 icon dimensions.
            let cx = unsafe { GetSystemMetrics(cx_metric) };
            // SAFETY: GetSystemMetrics reads immutable Win32 icon dimensions.
            let cy = unsafe { GetSystemMetrics(cy_metric) };
            // SAFETY: `instance` is the live current module and `LR_SHARED` returns a shared
            // module-lifetime HICON handle that must not be destroyed by the caller.
            unsafe {
                LoadImageW(
                    Some(instance),
                    w!("main_icon"),
                    IMAGE_ICON,
                    cx,
                    cy,
                    LR_SHARED,
                )
            }
        };

        let big = load_metric(SM_CXICON, SM_CYICON)?;
        let small = load_metric(SM_CXSMICON, SM_CYSMICON)?;

        // SAFETY: `hwnd` is owned by the live CreationContext window and `big` is a valid shared HICON.
        let _ = unsafe {
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(big.0 as isize)),
            )
        };
        // SAFETY: `hwnd` is owned by the live CreationContext window and `small` is a valid shared HICON.
        let _ = unsafe {
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(small.0 as isize)),
            )
        };
        Ok(())
    }

    /// Non-Windows platforms do not embed Win32 PE icon resources.
    ///
    /// # Errors
    /// Never fails on non-Windows targets.
    #[cfg(not(windows))]
    pub fn apply(_cc: &CreationContext<'_>) -> eyre::Result<()> {
        Ok(())
    }
}

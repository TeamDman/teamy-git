//! Only the dialog thread enters COM. Its interfaces and their allocations
//! never leave the apartment. The window stays responsive to capture and show.
use super::PathSelection;
use crate::operations::RepoBrowseOperation;
use eyre::WrapErr;
use raw_window_handle::HasWindowHandle;
use raw_window_handle::RawWindowHandle;
use std::ffi::c_void;
use std::num::NonZeroIsize;
use std::path::Path;
use windows::Win32::Foundation::ERROR_CANCELLED;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::CLSCTX_INPROC_SERVER;
use windows::Win32::System::Com::COINIT_APARTMENTTHREADED;
use windows::Win32::System::Com::COINIT_DISABLE_OLE1DDE;
use windows::Win32::System::Com::CoCreateInstance;
use windows::Win32::System::Com::CoInitializeEx;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Com::CoUninitialize;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::FOS_DONTADDTORECENT;
use windows::Win32::UI::Shell::FOS_FILEMUSTEXIST;
use windows::Win32::UI::Shell::FOS_FORCEFILESYSTEM;
use windows::Win32::UI::Shell::FOS_NOCHANGEDIR;
use windows::Win32::UI::Shell::FOS_PATHMUSTEXIST;
use windows::Win32::UI::Shell::FOS_PICKFOLDERS;
use windows::Win32::UI::Shell::FileOpenDialog;
use windows::Win32::UI::Shell::IFileOpenDialog;
use windows::Win32::UI::Shell::IShellItem;
use windows::Win32::UI::Shell::SHCreateItemFromParsingName;
use windows::Win32::UI::Shell::SIGDN_FILESYSPATH;
use windows::core::HRESULT;
use windows::core::HSTRING;
use windows::core::w;

pub(super) fn owner(frame: &eframe::Frame) -> Option<NonZeroIsize> {
    let RawWindowHandle::Win32(window) = frame.window_handle().ok()?.as_raw() else {
        return None;
    };
    Some(window.hwnd)
}

fn with_apartment<T>(run: impl FnOnce() -> eyre::Result<T>) -> eyre::Result<T> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: The local guard runs on this thread after all interfaces
            // have been dropped, including when the closure returns an error.
            unsafe { CoUninitialize() };
        }
    }
    // SAFETY: No reserved pointer. Both successful HRESULTs require a matching
    // CoUninitialize. An incompatible apartment fails before creating the guard.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.ok()?;
    let _apartment = Apartment;
    run()
}

fn item_at(path: &Path) -> eyre::Result<IShellItem> {
    let name = HSTRING::from(path.as_os_str());
    // SAFETY: The absolute path remains alive for the call. The returned
    // interface is used and released in this apartment.
    Ok(unsafe { SHCreateItemFromParsingName(&name, None) }?)
}

fn filesystem_path(item: &IShellItem) -> eyre::Result<String> {
    // SAFETY: The shell item is valid on this thread. On success the shell
    // transfers a NUL-terminated COM task allocation to us.
    let raw = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }?;
    // SAFETY: Read the string before freeing its backing allocation.
    let decoded = unsafe { raw.to_string() };
    // SAFETY: Release exactly the allocation from GetDisplayName even if the
    // path could not be decoded as a Rust string.
    unsafe { CoTaskMemFree(Some(raw.0.cast())) };
    decoded.wrap_err("Windows returned a path that cannot be represented as text.")
}

fn configure(selection: &PathSelection) -> eyre::Result<IFileOpenDialog> {
    // SAFETY: The calling thread initialized STA COM. Use the system file
    // dialog CLSID, no aggregation, and its matching interface.
    let dialog: IFileOpenDialog =
        unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }?;
    // SAFETY: The dialog is local to this apartment and has not been shown.
    let mut options = unsafe { dialog.GetOptions() }?
        | FOS_NOCHANGEDIR
        | FOS_FORCEFILESYSTEM
        | FOS_PATHMUSTEXIST
        | FOS_DONTADDTORECENT;
    if selection.jar {
        options |= FOS_FILEMUSTEXIST;
        let filter = COMDLG_FILTERSPEC {
            pszName: w!("Java archives (*.jar)"),
            pszSpec: w!("*.jar"),
        };
        // SAFETY: The filter strings are static, and the slice is valid during
        // this call on a newly created file dialog.
        unsafe { dialog.SetFileTypes(&[filter]) }?;
    } else {
        options |= FOS_PICKFOLDERS;
    }
    // SAFETY: The flags configure a single filesystem selection before Show.
    unsafe { dialog.SetOptions(options) }?;
    let title = HSTRING::from(selection.title);
    // SAFETY: The UTF-16 title stays alive for the call.
    unsafe { dialog.SetTitle(&title) }?;
    if let Some(start) = selection.start_dir()
        && let Ok(folder) = item_at(&start)
    {
        // SAFETY: Both interfaces are live in this STA. A disappearing start
        // folder should not prevent picking another location.
        let _ = unsafe { dialog.SetFolder(&folder) };
    }
    Ok(dialog)
}

pub(super) fn choose(
    owner: NonZeroIsize,
    selection: &PathSelection,
) -> eyre::Result<Option<String>> {
    with_apartment(|| {
        let dialog = configure(selection)?;
        let hwnd = HWND(owner.get() as *mut c_void);
        // SAFETY: The handle is borrowed from the live eframe window. The
        // launcher blocks closure for the duration of this modal operation.
        if let Err(error) = unsafe { dialog.Show(Some(hwnd)) } {
            if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                return Ok(None);
            }
            return Err(error.into());
        }
        // SAFETY: Show succeeded with single selection in this apartment.
        let item = unsafe { dialog.GetResult() }?;
        let value = filesystem_path(&item)?;
        let path = Path::new(&value);
        if selection.jar {
            eyre::ensure!(
                RepoBrowseOperation::is_jar(path) && path.is_file(),
                "Select a local .jar file."
            );
        } else {
            eyre::ensure!(path.is_dir(), "Select an accessible folder.");
        }
        Ok(Some(value))
    })
}

#[test]
fn real_windows_dialog_options_and_unicode_results_without_showing_a_window() {
    use super::SessionLauncherState;
    use crate::domain::LauncherMode;
    use crate::domain::LauncherPicker;
    use std::fs;
    use tempfile::TempDir;

    let dir = TempDir::new().unwrap();
    let folder = dir.path().join("folder Ω");
    fs::create_dir(&folder).unwrap();
    let archive = folder.join("example.jar");
    fs::write(&archive, b"test input").unwrap();
    let mut form = SessionLauncherState {
        base_folder: folder.display().to_string(),
        head_jar: archive.display().to_string(),
        ..SessionLauncherState::default()
    };
    with_apartment(|| {
        for (mode, target, path) in [
            (LauncherMode::Folders, LauncherPicker::BaseFolder, &folder),
            (LauncherMode::Jars, LauncherPicker::HeadJar, &archive),
        ] {
            form.mode = mode;
            let selection = PathSelection::new(&form, target)?;
            assert_eq!(selection.start_dir().as_deref(), Some(folder.as_path()));
            let dialog = configure(&selection)?;
            // SAFETY: This unshown dialog was created inside this STA.
            let options = unsafe { dialog.GetOptions() }?;
            assert!(options.contains(FOS_NOCHANGEDIR | FOS_FORCEFILESYSTEM | FOS_DONTADDTORECENT));
            assert_eq!(
                options.contains(FOS_PICKFOLDERS),
                mode == LauncherMode::Folders
            );
            if mode == LauncherMode::Jars {
                assert!(options.contains(FOS_FILEMUSTEXIST));
            }
            assert_eq!(
                filesystem_path(&item_at(path)?)?,
                path.display().to_string()
            );
        }
        Ok(())
    })
    .unwrap();
}

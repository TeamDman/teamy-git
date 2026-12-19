use image::ImageFormat;
use std::fs;
use std::path::Path;

#[test]
fn main_ico_contains_all_nine_png_frames() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/main.ico");
    let bytes = fs::read(&path).expect("resources/main.ico must exist");
    assert!(bytes.len() >= 6, "ICO header truncated");
    let reserved = u16::from_le_bytes([bytes[0], bytes[1]]);
    let icon_type = u16::from_le_bytes([bytes[2], bytes[3]]);
    let count = usize::from(u16::from_le_bytes([bytes[4], bytes[5]]));
    assert_eq!(reserved, 0);
    assert_eq!(icon_type, 1);
    assert_eq!(count, 9, "expected all 9 Windows icon sizes");

    let expected_sizes = [16u32, 24, 32, 48, 64, 72, 96, 128, 256];
    let mut found_sizes = Vec::with_capacity(count);
    for index in 0..count {
        let entry_offset = 6 + index * 16;
        let width = match bytes[entry_offset] {
            0 => 256u32,
            value => u32::from(value),
        };
        let height = match bytes[entry_offset + 1] {
            0 => 256u32,
            value => u32::from(value),
        };
        assert_eq!(width, height);
        let size = u32::from_le_bytes(
            bytes[entry_offset + 8..entry_offset + 12]
                .try_into()
                .expect("4-byte frame length"),
        ) as usize;
        let offset = u32::from_le_bytes(
            bytes[entry_offset + 12..entry_offset + 16]
                .try_into()
                .expect("4-byte frame offset"),
        ) as usize;
        let frame = &bytes[offset..offset + size];
        assert!(
            frame.starts_with(b"\x89PNG\r\n\x1a\n"),
            "expected PNG-backed ICO frame for {width}x{height}"
        );
        let decoded = image::load_from_memory_with_format(frame, ImageFormat::Png)
            .expect("valid PNG icon frame")
            .to_rgba8();
        assert_eq!((decoded.width(), decoded.height()), (width, height));
        assert!(
            decoded.pixels().any(|pixel| pixel.0[3] > 0),
            "icon frame {width}x{height} must have visible pixels"
        );
        found_sizes.push(width);
    }
    found_sizes.sort_unstable();
    assert_eq!(found_sizes, expected_sizes);
}

#[cfg(windows)]
#[test]
fn built_exe_embeds_main_icon_resource() {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::FreeLibrary;
    use windows::Win32::Foundation::HINSTANCE;
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::LibraryLoader::LOAD_LIBRARY_AS_DATAFILE;
    use windows::Win32::System::LibraryLoader::LOAD_LIBRARY_AS_IMAGE_RESOURCE;
    use windows::Win32::System::LibraryLoader::LoadLibraryExW;
    use windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics;
    use windows::Win32::UI::WindowsAndMessaging::IMAGE_ICON;
    use windows::Win32::UI::WindowsAndMessaging::LR_SHARED;
    use windows::Win32::UI::WindowsAndMessaging::LoadImageW;
    use windows::Win32::UI::WindowsAndMessaging::SM_CXICON;
    use windows::Win32::UI::WindowsAndMessaging::SM_CXSMICON;
    use windows::Win32::UI::WindowsAndMessaging::SM_CYICON;
    use windows::Win32::UI::WindowsAndMessaging::SM_CYSMICON;
    use windows::core::PCWSTR;
    use windows::core::w;

    struct DatafileModule(HMODULE);
    impl Drop for DatafileModule {
        fn drop(&mut self) {
            // SAFETY: This module was loaded exclusively by LoadLibraryExW in this test.
            let _ = unsafe { FreeLibrary(self.0) };
        }
    }

    let exe = Path::new(env!("CARGO_BIN_EXE_teamy-git"));
    let wide: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `wide` is a NUL-terminated UTF-16 path to the built executable.
    let module = unsafe {
        LoadLibraryExW(
            PCWSTR(wide.as_ptr()),
            None,
            LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE,
        )
    }
    .expect("load teamy-git.exe as image resource datafile");
    let guard = DatafileModule(module);
    let instance = HINSTANCE::from(guard.0);

    for (cx_metric, cy_metric) in [(SM_CXICON, SM_CYICON), (SM_CXSMICON, SM_CYSMICON)] {
        // SAFETY: GetSystemMetrics reads immutable icon dimensions.
        let cx = unsafe { GetSystemMetrics(cx_metric) };
        // SAFETY: GetSystemMetrics reads immutable icon dimensions.
        let cy = unsafe { GetSystemMetrics(cy_metric) };
        // SAFETY: `instance` is a valid image-resource module containing `main_icon`.
        let handle = unsafe {
            LoadImageW(
                Some(instance),
                w!("main_icon"),
                IMAGE_ICON,
                cx,
                cy,
                LR_SHARED,
            )
        }
        .expect("main_icon resource must be embedded in teamy-git.exe");
        assert!(!handle.is_invalid());
    }
}

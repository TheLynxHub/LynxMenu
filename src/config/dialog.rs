use std::path::PathBuf;

/// Opens a native Windows Save dialog for exporting LynxMenu settings as JSON.
/// Call from a background thread so the GPUI event loop stays responsive.
pub fn pick_settings_save_dialog(
    owner_hwnd_raw: isize,
    title: &str,
    filter_json_label: &str,
    filter_all_label: &str,
) -> Option<PathBuf> {
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST,
        FileSaveDialog, IFileSaveDialog, SIGDN_FILESYSPATH,
    };
    use windows::core::{HSTRING, PCWSTR};

    unsafe {
        let coinit_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| -> windows::core::Result<Option<PathBuf>> {
            let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL)?;
            dialog.SetOptions(
                FOS_OVERWRITEPROMPT | FOS_PATHMUSTEXIST | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR,
            )?;
            dialog.SetTitle(&HSTRING::from(title))?;
            dialog.SetDefaultExtension(&HSTRING::from("json"))?;
            dialog.SetFileName(&HSTRING::from("lynxmenu-settings.json"))?;

            let json_name = HSTRING::from(filter_json_label);
            let json_spec = HSTRING::from("*.json");
            let all_name = HSTRING::from(filter_all_label);
            let all_spec = HSTRING::from("*.*");
            let filters = [
                COMDLG_FILTERSPEC {
                    pszName: PCWSTR(json_name.as_ptr()),
                    pszSpec: PCWSTR(json_spec.as_ptr()),
                },
                COMDLG_FILTERSPEC {
                    pszName: PCWSTR(all_name.as_ptr()),
                    pszSpec: PCWSTR(all_spec.as_ptr()),
                },
            ];
            dialog.SetFileTypes(&filters)?;
            dialog.SetFileTypeIndex(1)?;

            let owner = (owner_hwnd_raw != 0).then(|| HWND(owner_hwnd_raw as *mut _));
            if let Err(err) = dialog.Show(owner) {
                if err.code() == ERROR_CANCELLED.to_hresult() {
                    return Ok(None);
                }
                return Err(err);
            }

            let item = dialog.GetResult()?;
            let path = item.GetDisplayName(SIGDN_FILESYSPATH)?.to_string()?;
            Ok(Some(PathBuf::from(path)))
        })();

        if coinit_ok {
            CoUninitialize();
        }
        result.ok().flatten()
    }
}

/// Opens a native Windows Open dialog for importing a LynxMenu settings JSON file.
/// Call from a background thread so the GPUI event loop stays responsive.
pub fn pick_settings_open_dialog(
    owner_hwnd_raw: isize,
    title: &str,
    filter_json_label: &str,
    filter_all_label: &str,
) -> Option<PathBuf> {
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST,
        FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
    };
    use windows::core::{HSTRING, PCWSTR};

    unsafe {
        let coinit_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| -> windows::core::Result<Option<PathBuf>> {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
            dialog.SetOptions(
                FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR,
            )?;
            dialog.SetTitle(&HSTRING::from(title))?;

            let json_name = HSTRING::from(filter_json_label);
            let json_spec = HSTRING::from("*.json");
            let all_name = HSTRING::from(filter_all_label);
            let all_spec = HSTRING::from("*.*");
            let filters = [
                COMDLG_FILTERSPEC {
                    pszName: PCWSTR(json_name.as_ptr()),
                    pszSpec: PCWSTR(json_spec.as_ptr()),
                },
                COMDLG_FILTERSPEC {
                    pszName: PCWSTR(all_name.as_ptr()),
                    pszSpec: PCWSTR(all_spec.as_ptr()),
                },
            ];
            dialog.SetFileTypes(&filters)?;
            dialog.SetFileTypeIndex(1)?;

            let owner = (owner_hwnd_raw != 0).then(|| HWND(owner_hwnd_raw as *mut _));
            if let Err(err) = dialog.Show(owner) {
                if err.code() == ERROR_CANCELLED.to_hresult() {
                    return Ok(None);
                }
                return Err(err);
            }

            let item = dialog.GetResult()?;
            let path = item.GetDisplayName(SIGDN_FILESYSPATH)?.to_string()?;
            Ok(Some(PathBuf::from(path)))
        })();

        if coinit_ok {
            CoUninitialize();
        }
        result.ok().flatten()
    }
}


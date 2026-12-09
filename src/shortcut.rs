//! Desktop and Start menu shortcuts, and the app id that ties the taskbar button to them.
use std::path::{Path, PathBuf};
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, SetCurrentProcessExplicitAppUserModelID, ShellLink, KF_FLAG_DEFAULT,
};

/// Same id on the window and on the shortcuts: a taskbar pin then reopens FIG Light through the Start menu shortcut.
pub const APP_ID: &str = "FIGLight.App";

pub fn set_app_id() {
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(APP_ID));
    }
}

fn known(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}

/// Where FIG Light keeps its own copy, so shortcuts survive cleaning out Downloads.
pub fn install_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Programs").join("FIG Light"))
}

/// Copy this exe to the install folder (unless it already runs from there). Returns the exe the shortcuts should open.
fn install() -> Option<PathBuf> {
    let me = std::env::current_exe().ok()?;
    let dir = install_dir()?;
    let target = dir.join("FIG Light.exe");
    let same = |a: &Path, b: &Path| a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy());
    if same(&me, &target) {
        return Some(target);
    }
    std::fs::create_dir_all(&dir).ok()?;
    std::fs::copy(&me, &target).ok()?;
    Some(target)
}

fn make_link(exe: &Path, lnk: &Path) -> windows::core::Result<()> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe.as_os_str()))?;
        if let Some(d) = exe.parent() { link.SetWorkingDirectory(&HSTRING::from(d.as_os_str()))?; }
        link.SetDescription(&HSTRING::from("Facebook and Instagram in one light app"))?;
        link.SetIconLocation(&HSTRING::from(exe.as_os_str()), 0)?;
        let store: IPropertyStore = link.cast()?;
        store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(APP_ID))?;
        store.Commit()?;
        let file: IPersistFile = link.cast()?;
        file.Save(PCWSTR(HSTRING::from(lnk.as_os_str()).as_ptr()), true)?;
    }
    Ok(())
}

/// Make the chosen shortcuts. Runs on its own thread; reports whether everything worked.
pub fn create(desktop: bool, start: bool) -> bool {
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    let Some(exe) = install() else { return false };
    let mut ok = true;
    if desktop {
        ok &= known(&FOLDERID_Desktop).is_some_and(|d| make_link(&exe, &d.join("FIG Light.lnk")).is_ok());
    }
    if start {
        ok &= known(&FOLDERID_Programs).is_some_and(|d| make_link(&exe, &d.join("FIG Light.lnk")).is_ok());
    }
    ok
}

use std::path::{Component, Path, PathBuf};

use windows::Win32::UI::Shell::PathIsNetworkPathW;
use windows::Win32::{Foundation::CloseHandle, Foundation::GENERIC_READ};
use windows::Win32::{
    Storage::FileSystem::CreateFileW, Storage::FileSystem::FILE_ATTRIBUTE_NORMAL,
    Storage::FileSystem::FILE_ID_INFO, Storage::FileSystem::FILE_SHARE_DELETE,
    Storage::FileSystem::FILE_SHARE_READ, Storage::FileSystem::FILE_SHARE_WRITE,
    Storage::FileSystem::FileIdInfo, Storage::FileSystem::GetDriveTypeW,
    Storage::FileSystem::GetFileInformationByHandleEx, Storage::FileSystem::GetFullPathNameW,
    Storage::FileSystem::GetLongPathNameW, Storage::FileSystem::OPEN_EXISTING,
};
use windows::core::PCWSTR;

use super::command::{EXPECTED_EXE_NAME, wide_null};

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_REMOTE: u32 = 4;

pub(crate) fn expected_install_root(local_app_data: &Path) -> PathBuf {
    local_app_data.join("Programs").join("VibeKey")
}

pub(crate) fn expected_executable(local_app_data: &Path) -> PathBuf {
    expected_install_root(local_app_data).join(EXPECTED_EXE_NAME)
}

pub(crate) fn normalize_path(path: &Path) -> Option<PathBuf> {
    let input = wide_null(&path.to_string_lossy());
    let full = query_path_api(|buffer| {
        // SAFETY: `input` is NUL-terminated; buffer length is reported in UTF-16 units.
        unsafe { GetFullPathNameW(PCWSTR(input.as_ptr()), Some(buffer), None) }
    })?;
    let long = query_path_api(|buffer| {
        let full_wide = wide_null(&full);
        // SAFETY: `full_wide` is NUL-terminated; buffer length is reported in UTF-16 units.
        unsafe { GetLongPathNameW(PCWSTR(full_wide.as_ptr()), Some(buffer)) }
    })
    .unwrap_or(full);
    Some(PathBuf::from(strip_verbatim_prefix(&long)))
}

pub(crate) fn paths_equal_ordinal_ignore_case(left: &Path, right: &Path) -> bool {
    let left = normalize_separators(&left.to_string_lossy());
    let right = normalize_separators(&right.to_string_lossy());
    left.eq_ignore_ascii_case(&right)
}

pub(crate) fn is_allowed_install_executable(path: &Path, local_app_data: &Path) -> bool {
    let Some(normalized) = normalize_path(path) else {
        return false;
    };
    if !normalized.is_absolute() {
        return false;
    }
    if !normalized
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(EXPECTED_EXE_NAME))
    {
        return false;
    }
    let expected_root = match normalize_path(&expected_install_root(local_app_data)) {
        Some(root) => root,
        None => expected_install_root(local_app_data),
    };
    if !path_is_under_root(&normalized, &expected_root) {
        return false;
    }
    if is_network_path(&normalized) || is_removable_or_remote_drive(&normalized) {
        return false;
    }
    true
}

pub(crate) fn same_executable_identity(left: &Path, right: &Path) -> bool {
    if let (Some(left_norm), Some(right_norm)) = (normalize_path(left), normalize_path(right))
        && paths_equal_ordinal_ignore_case(&left_norm, &right_norm)
    {
        return true;
    }
    match (file_identity(left), file_identity(right)) {
        (Some(left_id), Some(right_id)) => left_id == right_id,
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileIdentity {
    volume_serial: u64,
    file_id: [u8; 16],
}

fn file_identity(path: &Path) -> Option<FileIdentity> {
    let wide = wide_null(&path.to_string_lossy());
    // SAFETY: path is NUL-terminated; handle is closed via CloseHandle below.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    };
    let handle = handle.ok()?;
    struct HandleGuard(windows::Win32::Foundation::HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            // SAFETY: exclusively owns the CreateFileW handle.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
    let _guard = HandleGuard(handle);
    let mut info = FILE_ID_INFO::default();
    // SAFETY: handle is valid open file; info buffer matches FileIdInfo size.
    if unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileIdInfo,
            (&raw mut info).cast(),
            std::mem::size_of::<FILE_ID_INFO>() as u32,
        )
    }
    .is_err()
    {
        return None;
    }
    Some(FileIdentity {
        volume_serial: info.VolumeSerialNumber,
        file_id: info.FileId.Identifier,
    })
}

fn query_path_api(mut call: impl FnMut(&mut [u16]) -> u32) -> Option<String> {
    let mut buffer = vec![0_u16; 260];
    let mut len = call(&mut buffer);
    if len == 0 {
        return None;
    }
    if len as usize >= buffer.len() {
        buffer = vec![0_u16; len as usize + 1];
        len = call(&mut buffer);
        if len == 0 || len as usize >= buffer.len() {
            return None;
        }
    }
    buffer.truncate(len as usize);
    String::from_utf16(&buffer).ok()
}

fn strip_verbatim_prefix(path: &str) -> String {
    let normalized = normalize_separators(path);
    if let Some(rest) = normalized.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = normalized.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        normalized
    }
}

fn normalize_separators(path: &str) -> String {
    path.replace('/', "\\")
}

fn path_is_under_root(path: &Path, root: &Path) -> bool {
    let path_comps: Vec<_> = path.components().collect();
    let root_comps: Vec<_> = root.components().collect();
    if path_comps.len() < root_comps.len() {
        return false;
    }
    path_comps
        .iter()
        .zip(root_comps.iter())
        .all(|(left, right)| components_equal_ignore_case(left, right))
}

fn components_equal_ignore_case(left: &Component<'_>, right: &Component<'_>) -> bool {
    match (left, right) {
        (Component::Prefix(a), Component::Prefix(b)) => a
            .as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.as_os_str().to_string_lossy()),
        (Component::RootDir, Component::RootDir) => true,
        (Component::Normal(a), Component::Normal(b)) => a
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy()),
        (Component::CurDir, Component::CurDir) | (Component::ParentDir, Component::ParentDir) => {
            true
        }
        _ => false,
    }
}

fn is_network_path(path: &Path) -> bool {
    let wide = wide_null(&path.to_string_lossy());
    // SAFETY: path is NUL-terminated.
    unsafe { PathIsNetworkPathW(PCWSTR(wide.as_ptr())) }.as_bool()
        || path.to_string_lossy().starts_with(r"\\")
}

fn is_removable_or_remote_drive(path: &Path) -> bool {
    let Some(prefix) = drive_root(path) else {
        return false;
    };
    let wide = wide_null(&prefix);
    // SAFETY: drive root is NUL-terminated (e.g. `C:\`).
    let drive_type = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
    matches!(drive_type, DRIVE_REMOVABLE | DRIVE_REMOTE)
}

fn drive_root(path: &Path) -> Option<String> {
    let text = normalize_separators(&path.to_string_lossy());
    let bytes = text.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        let letter = text.chars().next()?;
        return Some(format!("{letter}:\\"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_expected_paths_use_programs_vibekey_and_path_under_root_is_case_insensitive() {
        expected_paths_use_programs_vibekey();
        path_under_root_is_case_insensitive();
    }

    fn expected_paths_use_programs_vibekey() {
        let root = Path::new(r"C:\Users\test\AppData\Local");
        assert_eq!(
            expected_install_root(root),
            PathBuf::from(r"C:\Users\test\AppData\Local\Programs\VibeKey")
        );
        assert_eq!(
            expected_executable(root),
            PathBuf::from(r"C:\Users\test\AppData\Local\Programs\VibeKey\vibekey-windows.exe")
        );
    }

    fn path_under_root_is_case_insensitive() {
        let root = Path::new(r"C:\Users\test\AppData\Local\Programs\VibeKey");
        let exe = Path::new(r"c:\users\test\appdata\local\programs\vibekey\vibekey-windows.exe");
        assert!(path_is_under_root(exe, root));
        assert!(!path_is_under_root(
            Path::new(r"C:\Users\test\Downloads\vibekey-windows.exe"),
            root
        ));
    }

    #[test]
    fn cases_strip_verbatim_prefix_for_comparison_and_ordinal_ignore_case_path_compare() {
        strip_verbatim_prefix_for_comparison();
        ordinal_ignore_case_path_compare();
    }

    fn strip_verbatim_prefix_for_comparison() {
        assert_eq!(
            strip_verbatim_prefix(r"\\?\C:\Users\test\AppData\Local\Programs\VibeKey\app.exe"),
            r"C:\Users\test\AppData\Local\Programs\VibeKey\app.exe"
        );
        assert_eq!(
            strip_verbatim_prefix(r"\\?\UNC\server\share\app.exe"),
            r"\\server\share\app.exe"
        );
    }

    fn ordinal_ignore_case_path_compare() {
        assert!(paths_equal_ordinal_ignore_case(
            Path::new(r"C:\Users\Test\AppData\Local\Programs\VibeKey\vibekey-windows.exe"),
            Path::new(r"c:\users\test\appdata\local\programs\vibekey\vibekey-windows.exe"),
        ));
        assert!(!paths_equal_ordinal_ignore_case(
            Path::new(r"C:\Users\Test\AppData\Local\Programs\VibeKey\vibekey-windows.exe"),
            Path::new(r"C:\Users\Test\AppData\Local\Programs\Other\vibekey-windows.exe"),
        ));
    }

    #[test]
    fn install_executable_policy_allows_only_programs_vibekey() {
        let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
            return;
        };
        let allowed = expected_executable(&local);
        assert!(is_allowed_install_executable(&allowed, &local));
        assert!(!is_allowed_install_executable(
            &local.join("Temp").join("vibekey-windows.exe"),
            &local
        ));
        assert!(!is_allowed_install_executable(
            Path::new(r"C:\Users\Public\Downloads\vibekey-windows.exe"),
            &local
        ));
        assert!(!is_allowed_install_executable(
            &expected_install_root(&local).join("other.exe"),
            &local
        ));
    }
}

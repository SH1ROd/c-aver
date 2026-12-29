#[cfg(windows)]
use std::ffi::OsString;
#[cfg(windows)]
use std::os::windows::ffi::OsStringExt;
#[cfg(windows)]
use std::ptr::{null, null_mut};

#[cfg(windows)]
use windows_sys::Win32::Foundation::{
    ERROR_NO_MORE_FILES, ERROR_SUCCESS, FILETIME, GetLastError, INVALID_HANDLE_VALUE,
};
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_COMPRESSED, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_OFFLINE,
    FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SPARSE_FILE, FIND_FIRST_EX_LARGE_FETCH, FindClose,
    FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW,
    GetCompressedFileSizeW, GetDiskFreeSpaceExW, WIN32_FIND_DATAW,
};
#[cfg(windows)]
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
#[cfg(windows)]
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
#[cfg(windows)]
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD, REG_EXPAND_SZ, REG_SZ, RegCloseKey,
    RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
};
#[cfg(windows)]
use windows_sys::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};

use crate::model::{SystemBaseline, VolumeInfo, WslDistroInfo};

const WINDOWS_TO_UNIX_EPOCH_100NS: u64 = 116_444_736_000_000_000;
const CF_UNICODETEXT: u32 = 13;

#[derive(Debug)]
pub struct RawEntry {
    pub name: String,
    pub is_dir: bool,
    pub is_reparse: bool,
    pub is_cloud_placeholder: bool,
    pub is_sparse_or_compressed: bool,
    pub logical_size: u64,
    pub mtime_unix: i64,
}

/// Convert a UTF-8 path to a null-terminated UTF-16 extended-length path (`\\?\...`)
/// to bypass MAX_PATH (260 chars) and skip Win32 path normalization overhead.
#[cfg(windows)]
fn to_extended_wide(path: &str) -> Vec<u16> {
    let mut wide = Vec::with_capacity(path.len() + 8);
    if !path.starts_with(r"\\?\") && !path.starts_with(r"\\.\") {
        if let Some(stripped) = path.strip_prefix(r"\\") {
            for u in r"\\?\UNC\".encode_utf16() {
                wide.push(u);
            }
            for u in stripped.encode_utf16() {
                wide.push(u);
            }
        } else {
            for u in r"\\?\".encode_utf16() {
                wide.push(u);
            }
            for u in path.encode_utf16() {
                wide.push(u);
            }
        }
    } else {
        for u in path.encode_utf16() {
            wide.push(u);
        }
    }
    wide.push(0);
    wide
}

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn filetime_to_unix(ft: FILETIME) -> i64 {
    let ticks = ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
    if ticks <= WINDOWS_TO_UNIX_EPOCH_100NS {
        return 0;
    }
    ((ticks - WINDOWS_TO_UNIX_EPOCH_100NS) / 10_000_000) as i64
}

/// Enumerate direct children of `dir_path` using `FindFirstFileExW` with
/// `FindExInfoBasic` + `FIND_FIRST_EX_LARGE_FETCH` for maximum throughput.
#[cfg(windows)]
pub fn read_dir_fast(dir_path: &str) -> Result<Vec<RawEntry>, u32> {
    let mut pattern = String::with_capacity(dir_path.len() + 2);
    pattern.push_str(dir_path);
    if !pattern.ends_with('\\') {
        pattern.push('\\');
    }
    pattern.push('*');

    let wide_pattern = to_extended_wide(&pattern);
    let mut find_data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };

    let handle = unsafe {
        FindFirstFileExW(
            wide_pattern.as_ptr(),
            FindExInfoBasic,
            (&mut find_data as *mut WIN32_FIND_DATAW).cast(),
            FindExSearchNameMatch,
            null_mut(),
            FIND_FIRST_EX_LARGE_FETCH,
        )
    };

    if handle == INVALID_HANDLE_VALUE {
        return Err(unsafe { GetLastError() });
    }

    let mut entries = Vec::with_capacity(32);

    loop {
        let name_slice = &find_data.cFileName;
        let len = name_slice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(name_slice.len());

        // Fast skip "." and ".." without heap allocation
        let is_dot = (len == 1 && name_slice[0] == b'.' as u16)
            || (len == 2 && name_slice[0] == b'.' as u16 && name_slice[1] == b'.' as u16);

        if !is_dot {
            let os_name = OsString::from_wide(&name_slice[..len]);
            let name = os_name.to_string_lossy().into_owned();
            let attrs = find_data.dwFileAttributes;

            let is_dir = (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0;
            let is_reparse = (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0;
            let is_cloud_placeholder = (attrs
                & (FILE_ATTRIBUTE_OFFLINE
                    | FILE_ATTRIBUTE_RECALL_ON_OPEN
                    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS))
                != 0;
            let is_sparse_or_compressed =
                (attrs & (FILE_ATTRIBUTE_SPARSE_FILE | FILE_ATTRIBUTE_COMPRESSED)) != 0;
            let logical_size =
                ((find_data.nFileSizeHigh as u64) << 32) | (find_data.nFileSizeLow as u64);
            let mtime_unix = filetime_to_unix(find_data.ftLastWriteTime);

            entries.push(RawEntry {
                name,
                is_dir,
                is_reparse,
                is_cloud_placeholder,
                is_sparse_or_compressed,
                logical_size,
                mtime_unix,
            });
        }

        let ok = unsafe { FindNextFileW(handle, &mut find_data) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            unsafe { FindClose(handle) };
            let _ = err == ERROR_NO_MORE_FILES;
            break;
        }
    }

    Ok(entries)
}

/// Query actual on-disk allocated size for sparse or NTFS-compressed files (e.g. WSL `.vhdx`).
#[cfg(windows)]
pub fn get_allocated_size(full_path: &str, fallback_logical: u64) -> u64 {
    let wide = to_extended_wide(full_path);
    let mut high: u32 = 0;
    let low = unsafe { GetCompressedFileSizeW(wide.as_ptr(), &mut high) };
    if low == u32::MAX {
        let err = unsafe { GetLastError() };
        if err != 0 {
            return fallback_logical;
        }
    }
    ((high as u64) << 32) | (low as u64)
}

/// Query volume total/used/free bytes via `GetDiskFreeSpaceExW`.
#[cfg(windows)]
pub fn query_volume_info(root: &str) -> Option<VolumeInfo> {
    let mut norm = root.to_string();
    if !norm.ends_with('\\') {
        norm.push('\\');
    }
    let wide = to_wide(&norm);
    let mut free_avail: u64 = 0;
    let mut total: u64 = 0;
    let mut total_free: u64 = 0;
    let ok =
        unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free_avail, &mut total, &mut total_free) };
    if ok == 0 || total == 0 {
        return None;
    }
    let used = total.saturating_sub(total_free);
    let free_pct = (total_free as f64 / total as f64) * 100.0;
    Some(VolumeInfo {
        total_bytes: total,
        used_bytes: used,
        free_bytes: total_free,
        free_pct: (free_pct * 100.0).round() / 100.0,
    })
}

/// Query a single root system file's size without opening the file handle.
#[cfg(windows)]
fn query_single_file_size(path: &str) -> Option<u64> {
    let wide = to_extended_wide(path);
    let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let handle = unsafe {
        FindFirstFileExW(
            wide.as_ptr(),
            FindExInfoBasic,
            (&mut data as *mut WIN32_FIND_DATAW).cast(),
            FindExSearchNameMatch,
            null_mut(),
            0,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return None;
    }
    unsafe { FindClose(handle) };
    Some(((data.nFileSizeHigh as u64) << 32) | (data.nFileSizeLow as u64))
}

/// Query Recycle Bin size & item count for the target drive via `SHQueryRecycleBinW`.
#[cfg(windows)]
fn query_recycle_bin(drive_root: &str) -> Option<(u64, u64)> {
    let wide = to_wide(drive_root);
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        i64Size: 0,
        i64NumItems: 0,
    };
    let hr = unsafe { SHQueryRecycleBinW(wide.as_ptr(), &mut info) };
    if hr == 0 {
        Some((info.i64Size.max(0) as u64, info.i64NumItems.max(0) as u64))
    } else {
        None
    }
}

/// Read-only query of registered WSL distributions from `HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss`.
/// Takes <1 ms and never boots or wakes any WSL VM.
#[cfg(windows)]
pub fn query_wsl_distros() -> Vec<WslDistroInfo> {
    let mut result = Vec::new();
    let subkey = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Lxss");
    let mut root_key: HKEY = null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_READ,
            &mut root_key,
        )
    };
    if status != ERROR_SUCCESS {
        return result;
    }

    let mut idx: u32 = 0;
    let mut name_buf = [0u16; 256];
    loop {
        let mut name_len = name_buf.len() as u32;
        let rc = unsafe {
            RegEnumKeyExW(
                root_key,
                idx,
                name_buf.as_mut_ptr(),
                &mut name_len,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        if rc != ERROR_SUCCESS {
            break;
        }
        idx += 1;

        let mut child_key: HKEY = null_mut();
        let rc_open =
            unsafe { RegOpenKeyExW(root_key, name_buf.as_ptr(), 0, KEY_READ, &mut child_key) };
        if rc_open != ERROR_SUCCESS {
            continue;
        }

        let dist_name = reg_read_string(child_key, "DistributionName");
        let base_path = reg_read_string(child_key, "BasePath")
            .map(|p| p.strip_prefix(r"\\?\").unwrap_or(&p).to_string());
        let version = reg_read_dword(child_key, "Version").unwrap_or(1);

        unsafe { RegCloseKey(child_key) };

        if let (Some(name), Some(base_path)) = (dist_name, base_path) {
            result.push(WslDistroInfo {
                name,
                base_path,
                version,
            });
        }
    }

    unsafe { RegCloseKey(root_key) };
    result.sort_by(|a, b| a.name.cmp(&b.name));
    result
}

#[cfg(windows)]
fn reg_read_string(key: HKEY, value_name: &str) -> Option<String> {
    let wname = to_wide(value_name);
    let mut val_type: u32 = 0;
    let mut byte_len: u32 = 0;
    let rc = unsafe {
        RegQueryValueExW(
            key,
            wname.as_ptr(),
            null_mut(),
            &mut val_type,
            null_mut(),
            &mut byte_len,
        )
    };
    if rc != ERROR_SUCCESS || byte_len == 0 || (val_type != REG_SZ && val_type != REG_EXPAND_SZ) {
        return None;
    }
    let mut buf = vec![0u16; (byte_len as usize).div_ceil(2)];
    let rc = unsafe {
        RegQueryValueExW(
            key,
            wname.as_ptr(),
            null_mut(),
            &mut val_type,
            buf.as_mut_ptr().cast::<u8>(),
            &mut byte_len,
        )
    };
    if rc != ERROR_SUCCESS {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(
        OsString::from_wide(&buf[..end])
            .to_string_lossy()
            .into_owned(),
    )
}

#[cfg(windows)]
fn reg_read_dword(key: HKEY, value_name: &str) -> Option<u32> {
    let wname = to_wide(value_name);
    let mut val_type: u32 = 0;
    let mut data: u32 = 0;
    let mut byte_len: u32 = std::mem::size_of::<u32>() as u32;
    let rc = unsafe {
        RegQueryValueExW(
            key,
            wname.as_ptr(),
            null_mut(),
            &mut val_type,
            (&mut data as *mut u32).cast::<u8>(),
            &mut byte_len,
        )
    };
    if rc == ERROR_SUCCESS && val_type == REG_DWORD {
        Some(data)
    } else {
        None
    }
}

/// Collect objective Windows root baseline facts (`hiberfil.sys`, `pagefile.sys`, `swapfile.sys`, Recycle Bin, WSL registry).
#[cfg(windows)]
pub fn query_system_baseline(root: &str) -> SystemBaseline {
    let drive_root = if root.len() >= 2 && root.as_bytes()[1] == b':' {
        format!("{}\\", &root[..2])
    } else {
        return SystemBaseline {
            wsl_distros: query_wsl_distros(),
            ..SystemBaseline::default()
        };
    };

    let hiberfil_bytes = query_single_file_size(&format!("{drive_root}hiberfil.sys"));
    let pagefile_bytes = query_single_file_size(&format!("{drive_root}pagefile.sys"));
    let swapfile_bytes = query_single_file_size(&format!("{drive_root}swapfile.sys"));
    let (recycle_bin_bytes, recycle_bin_items) = match query_recycle_bin(&drive_root) {
        Some((b, n)) => (Some(b), Some(n)),
        None => (None, None),
    };
    let wsl_distros = query_wsl_distros();

    SystemBaseline {
        hiberfil_bytes,
        pagefile_bytes,
        swapfile_bytes,
        recycle_bin_bytes,
        recycle_bin_items,
        wsl_distros,
    }
}

/// Copy UTF-8 text to the Windows clipboard (CF_UNICODETEXT).
#[cfg(windows)]
pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = wide.len() * std::mem::size_of::<u16>();

    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return Err(format!("OpenClipboard failed (err={})", GetLastError()));
        }
        if EmptyClipboard() == 0 {
            CloseClipboard();
            return Err(format!("EmptyClipboard failed (err={})", GetLastError()));
        }
        let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
        if hmem.is_null() {
            CloseClipboard();
            return Err("GlobalAlloc failed".to_string());
        }
        let ptr = GlobalLock(hmem);
        if ptr.is_null() {
            CloseClipboard();
            return Err("GlobalLock failed".to_string());
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr.cast::<u16>(), wide.len());
        GlobalUnlock(hmem);

        if SetClipboardData(CF_UNICODETEXT, hmem).is_null() {
            CloseClipboard();
            return Err(format!("SetClipboardData failed (err={})", GetLastError()));
        }
        CloseClipboard();
    }
    let _ = null::<u16>();
    Ok(())
}

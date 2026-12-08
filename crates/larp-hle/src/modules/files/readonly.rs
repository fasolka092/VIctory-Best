//! The package is read-only, as on the console: a title cannot change the
//! folder it was installed to. Here that folder is the user's own copy of
//! the title, so every write the title asks for there (opening for writing,
//! creating, deleting, moving, renaming, copying onto, changing attributes
//! or times) is refused with `ERROR_ACCESS_DENIED` (`EACCES` for the C
//! runtime) and logged, whether the title names it through the package
//! drive (`G:\..`) or by its host path. Reads are unchanged.

use std::path::Path;
use std::sync::Mutex;

use windows_sys::Win32::Foundation::SetLastError;
use windows_sys::Win32::Storage::FileSystem::{
    GetFileAttributesW, GetFullPathNameW, GetShortPathNameW, INVALID_FILE_ATTRIBUTES,
};

/// The read-only host roots, full and upper-case, without trailing
/// separators: each in its long and, where the volume has them, short form.
static ROOTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

const ERROR_ACCESS_DENIED: u32 = 5;
const EACCES: i32 = 13;

/// Makes the host folder `root` read-only to the title.
pub fn protect(root: &Path) {
    // (A title run by its file name alone: its folder is the current one.)
    let root = if root.as_os_str().is_empty() {
        Path::new(".")
    } else {
        root
    };
    let wide: Vec<u16> = root.as_os_str().encode_wide_nul().collect();
    let mut forms = Vec::new();
    if let Some(full) = full_path(&wide) {
        forms.push(full);
    }
    // SAFETY: a NUL-terminated path, a sizing call, then one with room.
    let short = unsafe {
        let n = GetShortPathNameW(wide.as_ptr(), std::ptr::null_mut(), 0);
        let mut out = vec![0u16; n as usize];
        let m = GetShortPathNameW(wide.as_ptr(), out.as_mut_ptr(), n);
        (m > 0 && m < n).then(|| {
            out.truncate(m as usize);
            out.push(0);
            out
        })
    };
    if let Some(full) = short.and_then(|s| full_path(&s)) {
        forms.push(full);
    }
    tracing::info!(root = %root.display(), "the package folder is read-only to the title");
    let mut roots = ROOTS.lock().unwrap_or_else(|e| e.into_inner());
    for f in forms {
        if !roots.contains(&f) {
            roots.push(f);
        }
    }
}

trait WideNul {
    fn encode_wide_nul(&self) -> impl Iterator<Item = u16>;
}

impl WideNul for std::ffi::OsStr {
    fn encode_wide_nul(&self) -> impl Iterator<Item = u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().chain(std::iter::once(0))
    }
}

/// `path` (UTF-16, NUL-terminated or not) made absolute by the host, `..`
/// resolved, upper-case, `\\?\` and trailing separators dropped.
fn full_path(path: &[u16]) -> Option<String> {
    let mut p: Vec<u16> = path.iter().copied().take_while(|&c| c != 0).collect();
    if p.is_empty() {
        return None;
    }
    p.push(0);
    // SAFETY: a NUL-terminated path, a sizing call, then one with room.
    let full = unsafe {
        let n = GetFullPathNameW(p.as_ptr(), 0, std::ptr::null_mut(), std::ptr::null_mut());
        if n == 0 {
            return None;
        }
        let mut out = vec![0u16; n as usize];
        let m = GetFullPathNameW(p.as_ptr(), n, out.as_mut_ptr(), std::ptr::null_mut());
        if m == 0 || m >= n {
            return None;
        }
        out.truncate(m as usize);
        out
    };
    let s = String::from_utf16_lossy(&full).replace('/', "\\");
    let s = match s.strip_prefix(r"\\?\UNC\") {
        Some(unc) => format!(r"\\{unc}"),
        None => s.strip_prefix(r"\\?\").map_or(s.clone(), str::to_owned),
    };
    let mut s = s.to_uppercase();
    while s.len() > 3 && s.ends_with('\\') {
        s.pop();
    }
    Some(s)
}

/// Whether the host path `path` lies in a read-only folder.
pub(super) fn protected(path: &[u16]) -> bool {
    let roots = ROOTS.lock().unwrap_or_else(|e| e.into_inner());
    if roots.is_empty() {
        return false;
    }
    let Some(full) = full_path(path) else {
        return false;
    };
    roots.iter().any(|r| {
        full == *r
            || full
                .strip_prefix(r.as_str())
                .is_some_and(|rest| rest.starts_with('\\') || r.ends_with('\\'))
    })
}

/// Whether the host path exists (a file or a folder).
fn exists(path: &[u16]) -> bool {
    let mut p: Vec<u16> = path.iter().copied().take_while(|&c| c != 0).collect();
    p.push(0);
    // SAFETY: a NUL-terminated path.
    unsafe { GetFileAttributesW(p.as_ptr()) != INVALID_FILE_ATTRIBUTES }
}

/// Refuses `what` on `path`: the host's last error, and a warning.
pub(super) fn refuse(what: &str, path: &[u16]) {
    let shown: Vec<u16> = path.iter().copied().take_while(|&c| c != 0).collect();
    tracing::warn!(
        call = what,
        path = %String::from_utf16_lossy(&shown),
        "a write into the read-only package refused"
    );
    // SAFETY: plain thread error state.
    unsafe { SetLastError(ERROR_ACCESS_DENIED) };
}

/// Refuses a C runtime call: `errno` too.
pub(super) fn refuse_crt(what: &str, path: &[u16]) {
    refuse(what, path);
    let errno = super::host!("ucrtbase.dll", "_errno": extern "C" fn() -> *mut i32)();
    if !errno.is_null() {
        // SAFETY: the C runtime's thread errno.
        unsafe { *errno = EACCES };
    }
}

/// `CreateFile*`: whether `access`, `disposition` or `flags` would change
/// what lies at `path` (a missing file that `OPEN_ALWAYS` would create).
pub(super) fn opens_for_writing(path: &[u16], access: u32, disposition: u32, flags: u32) -> bool {
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const GENERIC_ALL: u32 = 0x1000_0000;
    const MAXIMUM_ALLOWED: u32 = 0x0200_0000;
    // FILE_WRITE_DATA, FILE_APPEND_DATA, FILE_WRITE_EA, FILE_WRITE_ATTRIBUTES,
    // DELETE, WRITE_DAC, WRITE_OWNER.
    const WRITES: u32 = 0x2 | 0x4 | 0x10 | 0x100 | 0x1_0000 | 0x4_0000 | 0x8_0000;
    const CREATE_NEW: u32 = 1;
    const CREATE_ALWAYS: u32 = 2;
    const OPEN_ALWAYS: u32 = 4;
    const TRUNCATE_EXISTING: u32 = 5;
    const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;
    access & (GENERIC_WRITE | GENERIC_ALL | MAXIMUM_ALLOWED | WRITES) != 0
        || matches!(disposition, CREATE_NEW | CREATE_ALWAYS | TRUNCATE_EXISTING)
        || disposition == OPEN_ALWAYS && !exists(path)
        || flags & FILE_FLAG_DELETE_ON_CLOSE != 0
}

/// A C runtime mode string (`"rb"`, `"w+"`, `"a, ccs=UTF-8"`), wide: whether
/// it writes.
pub(super) fn mode_writes(mode: &[u16]) -> bool {
    mode.iter()
        .take_while(|&&c| c != 0 && c != u16::from(b','))
        .any(|&c| b"wa+".map(u16::from).contains(&c))
}

/// `_open` flags: whether they write (`_O_WRONLY`, `_O_RDWR`, `_O_APPEND`,
/// `_O_CREAT`, `_O_TRUNC`, `_O_TEMPORARY`).
pub(super) fn open_flags_write(flags: i32) -> bool {
    flags & (0x1 | 0x2 | 0x8 | 0x100 | 0x200 | 0x40) != 0
}

/// `std::ios_base::openmode`: whether it writes (`out`, `app`, `trunc`).
pub(super) fn openmode_writes(mode: i32) -> bool {
    mode & (0x2 | 0x8 | 0x10) != 0
}

use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*,
    Security::*,
    System::{
        Memory::SetSystemFileCacheSize, ProcessStatus::*, RemoteDesktop::ProcessIdToSessionId,
        Threading::*,
    },
    UI::{
        Shell::IsUserAnAdmin,
        WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    },
};

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQuerySystemInformation(class: u32, data: *mut c_void, len: u32, returned: *mut u32)
    -> i32;
    fn NtSetSystemInformation(class: u32, data: *const c_void, len: u32) -> i32;
}

#[repr(C)]
#[derive(Default)]
struct FileCache {
    current: usize,
    peak: usize,
    faults: u32,
    minimum: usize,
    maximum: usize,
    including_transition: usize,
    peak_including_transition: usize,
    repurpose: u32,
    flags: u32,
}

#[derive(Default, Copy, Clone, Debug)]
pub struct Meter {
    pub used: usize,
    pub total: usize,
}
impl Meter {
    pub fn percent(self) -> f32 {
        if self.total == 0 {
            0.
        } else {
            (self.used as f32 * 100. / self.total as f32).min(100.)
        }
    }
    pub fn free(self) -> usize {
        self.total.saturating_sub(self.used)
    }
}
pub fn bytes(n: usize) -> String {
    let mb = n as f64 / 1048576.;
    if mb >= 1024. {
        format!("{:.2} GB", mb / 1024.)
    } else {
        format!("{mb:.1} MB")
    }
}
unsafe extern "system" fn page_file(
    ctx: *mut c_void,
    file: *mut ENUM_PAGE_FILE_INFORMATION,
    _: *const u16,
) -> i32 {
    unsafe {
        let pages = &mut *ctx.cast::<Meter>();
        pages.total = pages.total.saturating_add((*file).TotalSize);
        pages.used = pages.used.saturating_add((*file).TotalInUse);
    }
    1
}
pub fn read() -> Option<[Meter; 3]> {
    unsafe {
        let mut info = PERFORMANCE_INFORMATION::default();
        if K32GetPerformanceInfo(&mut info, size_of_val(&info) as u32) == 0
            || info.PhysicalTotal == 0
        {
            return None;
        }
        let scale = |pages: usize| pages.saturating_mul(info.PageSize);
        let ram = Meter {
            total: scale(info.PhysicalTotal),
            used: scale(info.PhysicalTotal.saturating_sub(info.PhysicalAvailable)),
        };
        let mut page = Meter::default();
        if K32EnumPageFilesW(Some(page_file), (&raw mut page).cast()) != 0 {
            page.total = scale(page.total);
            page.used = scale(page.used);
        } else {
            page = Meter::default()
        }
        let mut cache = FileCache::default();
        let working = if NtQuerySystemInformation(
            21,
            (&raw mut cache).cast(),
            size_of_val(&cache) as u32,
            null_mut(),
        ) >= 0
        {
            Meter {
                used: cache.current,
                total: cache.peak.max(cache.current),
            }
        } else {
            Meter::default()
        };
        Some([ram, page, working])
    }
}
pub fn admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}
pub const REGIONS: [&str; 5] = [
    "App working sets",
    "System file cache",
    "Low-priority standby list",
    "Standby list",
    "Modified page list",
];
pub const DEFAULT: [bool; 5] = [true, false, false, false, false];

fn privilege(name: &str, work: impl FnOnce() -> bool) -> bool {
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        ) == 0
        {
            return false;
        }
        let mut state = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            ..Default::default()
        };
        let mut old = TOKEN_PRIVILEGES::default();
        let mut len = 0;
        let name: Vec<_> = name.encode_utf16().chain([0]).collect();
        state.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        let ok = LookupPrivilegeValueW(null(), name.as_ptr(), &mut state.Privileges[0].Luid) != 0
            && AdjustTokenPrivileges(
                token,
                0,
                &state,
                size_of_val(&old) as u32,
                &mut old,
                &mut len,
            ) != 0
            && GetLastError() == ERROR_SUCCESS;
        let result = ok && work();
        if ok {
            AdjustTokenPrivileges(token, 0, &old, 0, null_mut(), null_mut());
        }
        CloseHandle(token);
        result
    }
}
fn trim(pid: u32, session: u32) -> bool {
    unsafe {
        let mut sid = 0;
        let mut focus = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut focus);
        if pid <= 4
            || pid == focus
            || pid == std::process::id()
            || ProcessIdToSessionId(pid, &mut sid) == 0
            || sid != session
            || sid == 0
        {
            return false;
        }
        let h = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA,
            0,
            pid,
        );
        if h.is_null() {
            return false;
        }
        let mut critical = 1;
        let result =
            IsProcessCritical(h, &mut critical) != 0 && critical == 0 && K32EmptyWorkingSet(h) != 0;
        CloseHandle(h);
        result
    }
}
fn working_sets() -> usize {
    let mut list = vec![0u32; 16384];
    let mut len = 0;
    let mut session = 0;
    unsafe {
        if ProcessIdToSessionId(std::process::id(), &mut session) == 0
            || K32EnumProcesses(list.as_mut_ptr(), size_of_val(&list[..]) as u32, &mut len) == 0
        {
            return 0;
        }
    }
    list.into_iter()
        .take(len as usize / 4)
        .filter(|&pid| trim(pid, session))
        .count()
}
fn memory_list(op: u32) -> bool {
    privilege("SeProfileSingleProcessPrivilege", || unsafe {
        NtSetSystemInformation(80, (&raw const op).cast(), 4) >= 0
    })
}
pub fn clean(regions: [bool; 5]) -> String {
    let before = read();
    let mut report = vec![];
    if regions[0] {
        report.push(format!("{} apps trimmed", working_sets()))
    }
    if regions[1] {
        let ok = privilege("SeIncreaseQuotaPrivilege", || unsafe {
            SetSystemFileCacheSize(usize::MAX, usize::MAX, 0) != 0
        });
        report.push(
            if ok {
                "File cache trimmed"
            } else {
                "File cache unavailable"
            }
            .to_owned(),
        );
    }
    for (index, command) in [(4, 3), (2, 5), (3, 4)] {
        if regions[index] {
            report.push(format!(
                "{} {}",
                REGIONS[index],
                if memory_list(command) {
                    "done"
                } else {
                    "unavailable"
                }
            ))
        }
    }
    std::thread::sleep(Duration::from_millis(350));
    if let (Some(a), Some(b)) = (before, read()) {
        let diff = b[0].free() as i64 - a[0].free() as i64;
        report.insert(
            0,
            format!(
                "Available RAM {}{}",
                if diff >= 0 { "+" } else { "-" },
                bytes(diff.unsigned_abs() as usize)
            ),
        );
    }
    report.join("  ·  ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counters() {
        let m = read().unwrap();
        assert!(m[0].total > 0);
        for meter in m {
            assert!(meter.percent() <= 100.)
        }
    }
    #[test]
    fn missing_counter() {
        assert_eq!(Meter::default().percent(), 0.);
        assert_eq!(Meter { used: 5, total: 3 }.free(), 0)
    }
    #[test]
    fn trim_disposable_child() {
        let mut process = std::process::Command::new("ping.exe")
            .args(["-n", "15", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let mut session = 0;
        unsafe {
            ProcessIdToSessionId(std::process::id(), &mut session);
        }
        let result = trim(process.id(), session);
        let alive = process.try_wait().unwrap().is_none();
        let _ = process.kill();
        let _ = process.wait();
        assert!(alive && result);
        assert!(!trim(std::process::id(), session));
    }
}

//! Open Windows Task Manager sorted by a chosen resource column.
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetExitCodeProcess, WaitForSingleObject, CREATE_NO_WINDOW};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

pub const CLOSE_TASK: &str = "Smooth Remaster - Close Task Manager";

const FLAG_HIDDEN: u32 = 0x0100_0000;
const FLAG_SORTED: u32 = 0x0200_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Col {
    Cpu,
    Memory,
    Disk,
    Network,
    Gpu,
}

impl Col {
    pub fn id(self) -> &'static str {
        match self {
            Col::Cpu => "TmColCPUPercent",
            Col::Memory => "TmColMemory",
            Col::Disk => "TmColDisk",
            Col::Network => "TmColNetwork",
            Col::Gpu => "TmColGPUPercent",
        }
    }
}

/// Update `TabId == 0` in Task Manager's `settings.json` so `col_id` is the only sorted column.
pub fn sort_json(json: &str, col_id: &str) -> Option<String> {
    let mut root: serde_json::Value = serde_json::from_str(json).ok()?;
    let lists = root.get_mut("ListSettings")?.get_mut("Lists")?.as_array_mut()?;
    let tab0 = lists.iter_mut().find(|l| l.get("TabId").and_then(|t| t.as_u64()) == Some(0))?;
    let cols = tab0.get_mut("Columns")?.as_array_mut()?;
    if !cols.iter().any(|c| c.get("ColElementId").and_then(|id| id.as_str()) == Some(col_id)) {
        return None;
    }
    for c in cols.iter_mut() {
        let target = c.get("ColElementId").and_then(|id| id.as_str()) == Some(col_id);
        if let Some(flags) = c.get_mut("Flags") {
            if let Some(v) = flags.as_u64() {
                let mut f = (v as u32) & !FLAG_SORTED;
                if target {
                    f = (f | FLAG_SORTED) & !FLAG_HIDDEN;
                }
                *flags = serde_json::Value::from(f);
            }
        }
    }
    serde_json::to_string(&root).ok()
}

fn is_running() -> bool {
    let mut my_session = 0u32;
    unsafe {
        let _ = ProcessIdToSessionId(GetCurrentProcessId(), &mut my_session);
    }
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        let mut found = false;
        while more {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..len]);
            if name.eq_ignore_ascii_case("Taskmgr.exe") {
                let mut sess = 0u32;
                if ProcessIdToSessionId(e.th32ProcessID, &mut sess).is_ok() && sess == my_session {
                    found = true;
                    break;
                }
            }
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
        found
    }
}

fn settings_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|b| PathBuf::from(b).join(r"Microsoft\Windows\TaskManager\settings.json"))
}

fn run_hidden(exe: &str, args: &[&str], timeout_ms: u64) -> bool {
    let Ok(mut child) = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
    else {
        return false;
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if start.elapsed().as_millis() as u64 >= timeout_ms => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => return false,
        }
    }
}

fn create_close_task() -> bool {
    let params = HSTRING::from(concat!(
        "-NoProfile -Command \"Register-ScheduledTask -Force -TaskName 'Smooth Remaster - Close Task Manager' ",
        "-Action (New-ScheduledTaskAction -Execute ($env:SystemRoot+'\\System32\\taskkill.exe') -Argument '/IM Taskmgr.exe') ",
        "-Principal (New-ScheduledTaskPrincipal -UserId ([System.Security.Principal.WindowsIdentity]::GetCurrent().Name) -LogonType Interactive -RunLevel Highest) ",
        "-Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -Hidden)\""
    ));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: w!("powershell.exe"),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut info).is_err() || info.hProcess.is_invalid() {
            return false;
        }
        let wait = WaitForSingleObject(info.hProcess, 60_000);
        let mut code = 1u32;
        let ok = wait == WAIT_OBJECT_0 && GetExitCodeProcess(info.hProcess, &mut code).is_ok() && code == 0;
        let _ = CloseHandle(info.hProcess);
        ok
    }
}

fn close() -> bool {
    static DECLINED: AtomicBool = AtomicBool::new(false);
    if DECLINED.load(Ordering::Relaxed) {
        return false;
    }
    if !run_hidden("schtasks.exe", &["/run", "/tn", CLOSE_TASK], 5000) {
        if !create_close_task() {
            DECLINED.store(true, Ordering::Relaxed);
            return false;
        }
        if !run_hidden("schtasks.exe", &["/run", "/tn", CLOSE_TASK], 5000) {
            return false;
        }
    }
    let start = Instant::now();
    while is_running() {
        if start.elapsed() >= Duration::from_secs(5) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    true
}

fn run_one(col: Col) {
    let still_open = is_running() && !close();
    if !still_open {
        if let Some(path) = settings_path() {
            if let Ok(raw) = std::fs::read_to_string(&path) {
                if let Some(updated) = sort_json(&raw, col.id()) {
                    let tmp = path.with_extension("json.tmp");
                    if std::fs::write(&tmp, updated).is_ok() && std::fs::rename(&tmp, &path).is_err() {
                        let _ = std::fs::remove_file(&tmp);
                    }
                }
            }
        }
    }
    crate::util::run("taskmgr.exe", if still_open { "" } else { "/0" }, false);
}

struct Queue {
    next: Option<Col>,
    running: bool,
}

fn enqueue(q: &Mutex<Queue>, col: Col) -> bool {
    let mut q = q.lock().unwrap();
    q.next = Some(col);
    if q.running {
        false
    } else {
        q.running = true;
        true
    }
}

fn dequeue(q: &Mutex<Queue>) -> Option<Col> {
    let mut q = q.lock().unwrap();
    match q.next.take() {
        Some(col) => Some(col),
        None => {
            q.running = false;
            None
        }
    }
}

pub fn open(col: Col) {
    static QUEUE: Mutex<Queue> = Mutex::new(Queue { next: None, running: false });
    if !enqueue(&QUEUE, col) {
        return;
    }
    while let Some(col) = dequeue(&QUEUE) {
        run_one(col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"Version":1,"ListSettings":{"Lists":[{"TabId":0,"SortDir":1,"Columns":[{"ColElementId":"TmColCPUPercent","Flags":33554432},{"ColElementId":"TmColMemory","Flags":0},{"ColElementId":"TmColGPUPercent","Flags":16777216}]},{"TabId":1,"Columns":[{"ColElementId":"TmColCPUPercent","Flags":33554432}]}]},"Extra":"keep"}"#;

    #[test]
    fn sort_json_switches_sorted_column_and_unhides_gpu() {
        let out = sort_json(SAMPLE, "TmColGPUPercent").expect("valid json");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        let tab0 = &v["ListSettings"]["Lists"][0];
        assert_eq!(tab0["SortDir"], 1);
        assert_eq!(tab0["Columns"][0]["Flags"], 0);
        assert_eq!(tab0["Columns"][1]["Flags"], 0);
        assert_eq!(tab0["Columns"][2]["Flags"], FLAG_SORTED);
        // Other tabs and top-level keys stay untouched.
        assert_eq!(v["ListSettings"]["Lists"][1]["Columns"][0]["Flags"], FLAG_SORTED);
        assert_eq!(v["Extra"], "keep");
        // Key order is preserved.
        let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, ["Version", "ListSettings", "Extra"]);
    }

    #[test]
    fn sort_json_rejects_missing_column_and_invalid_json() {
        assert_eq!(sort_json(SAMPLE, "TmColMissing"), None);
        assert_eq!(sort_json("{broken", "TmColCPUPercent"), None);
    }

    #[test]
    fn last_request_wins_in_queue() {
        let q = Mutex::new(Queue { next: None, running: false });
        assert!(enqueue(&q, Col::Cpu));
        assert!(!enqueue(&q, Col::Memory));
        assert!(!enqueue(&q, Col::Gpu));
        assert_eq!(dequeue(&q), Some(Col::Cpu));
        assert!(!enqueue(&q, Col::Disk));
        assert!(!enqueue(&q, Col::Network));
        assert_eq!(dequeue(&q), Some(Col::Network));
        assert_eq!(dequeue(&q), None);
        assert!(enqueue(&q, Col::Memory));
        assert_eq!(dequeue(&q), Some(Col::Memory));
        assert_eq!(dequeue(&q), None);
    }
}

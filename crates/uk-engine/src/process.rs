//! What differs between the systems: process groups, signals, priority.

use std::process::{Command, Stdio};

use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};

use crate::Record;

/// When a running process started, in seconds since 1970. None when it has ended, even if nobody waited for it yet.
pub fn started_sec(pid: u32) -> Option<u64> {
    let pid = Pid::from_u32(pid);
    let mut system = System::new().ok()?;
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing());
    let process = system.process(pid)?;
    (!matches!(process.status(), ProcessStatus::Zombie | ProcessStatus::Dead)).then(|| process.start_time())
}

/// The process of the record, not a later one that got its id. Linux computes the start from the time of the boot,
/// which moves a little when the clock is set.
pub fn is_running(record: &Record) -> bool {
    started_sec(record.pid).is_some_and(|t| t.abs_diff(record.started_sec) <= 2)
}

pub fn has_user_systemd() -> bool {
    cfg!(target_os = "linux")
        && Command::new("systemctl")
            .args(["--user", "show", "--property=Version"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
}

/// In a group of its own: its helpers can be ended with it, and Ctrl+C in a terminal does not reach it.
#[cfg(unix)]
pub fn own_group(command: &mut Command, low_priority: bool) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
    if low_priority {
        // SAFETY: setpriority is a plain system call, allowed between fork and exec.
        unsafe {
            command.pre_exec(|| {
                libc::setpriority(libc::PRIO_PROCESS, 0, 10);
                Ok(())
            })
        };
    }
}

#[cfg(windows)]
pub fn own_group(command: &mut Command, low_priority: bool) {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let priority = if low_priority { BELOW_NORMAL_PRIORITY_CLASS } else { 0 };
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW | priority);
}

#[cfg(unix)]
pub fn ask_to_end(pid: u32) {
    // SAFETY: a plain system call. The caller has checked that the process is the engine.
    unsafe { libc::kill(pid as i32, libc::SIGTERM) };
}

/// Windows has no way to ask a program without a window. The engine continues an interrupted song at its next start.
#[cfg(windows)]
pub fn ask_to_end(pid: u32) {
    end_by_force(None, Some(pid));
}

/// Ends what is left of the group, and the process itself.
#[cfg(unix)]
pub fn end_by_force(group: Option<u32>, pid: Option<u32>) {
    // SAFETY: plain system calls. An id stays taken while a group with that number has members, so this cannot reach
    // a stranger's group as long as the engine or a helper lives; with nobody left it fails.
    unsafe {
        if let Some(group) = group {
            libc::kill(-(group as i32), libc::SIGKILL);
        }
        if let Some(pid) = pid {
            libc::kill(pid as i32, libc::SIGKILL);
        }
    }
}

#[cfg(windows)]
pub fn end_by_force(group: Option<u32>, pid: Option<u32>) {
    for pid in group.into_iter().chain(pid) {
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

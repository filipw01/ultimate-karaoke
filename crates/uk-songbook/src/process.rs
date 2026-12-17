use std::io;
use std::path::Path;
use std::process::Stdio;

use tokio::process::{Child, Command};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A program without a window and without input, killed when its handle is dropped.
pub(crate) fn hidden(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// Starts it at idle priority: the sound of the party (the song, the microphones) always gets the processor first.
pub(crate) fn start_idle(command: &mut Command) -> io::Result<Child> {
    #[cfg(windows)]
    {
        const IDLE_PRIORITY_CLASS: u32 = 0x40;
        command.creation_flags(CREATE_NO_WINDOW | IDLE_PRIORITY_CLASS);
    }
    let program = command.spawn()?;
    #[cfg(unix)]
    if let Some(pid) = program.id().and_then(|id| rustix::process::Pid::from_raw(id as i32)) {
        const IDLE: i32 = 19;
        // If the system refuses, it is one thread for a short time either way.
        let _ = rustix::process::setpriority_process(Some(pid), IDLE);
    }
    Ok(program)
}

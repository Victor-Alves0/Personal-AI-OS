//! What changes from one operating system to another. No project rules here.
//!
//! This is the only crate allowed to use `unsafe`, for the system calls that
//! the standard library does not offer yet.
#![deny(unsafe_op_in_unsafe_fn)]

pub mod channel;

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::process::Command;

/// Randomness fit for keys, from the operating system.
#[cfg(unix)]
pub fn random(out: &mut [u8]) -> io::Result<()> {
    use std::io::Read;
    std::fs::File::open("/dev/urandom")?.read_exact(out)
}

#[cfg(windows)]
pub fn random(out: &mut [u8]) -> io::Result<()> {
    #[link(name = "bcryptprimitives", kind = "raw-dylib")]
    unsafe extern "system" {
        fn ProcessPrng(data: *mut u8, len: usize) -> i32;
    }
    // SAFETY: the pointer and the length describe one valid slice.
    if unsafe { ProcessPrng(out.as_mut_ptr(), out.len()) } != 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute())
}

fn folder(windows: &str, mac: &str, xdg: &str, home: &str) -> io::Result<PathBuf> {
    let base = if cfg!(windows) {
        var(windows)
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join(mac))
    } else {
        var(xdg).or_else(|| var("HOME").map(|h| h.join(home)))
    };
    base.map(|b| b.join("paios")).ok_or_else(|| io::Error::other("cannot find your home folder"))
}

/// Where the vault lives unless told otherwise.
pub fn vault_dir() -> io::Result<PathBuf> {
    Ok(folder("APPDATA", "Library/Application Support", "XDG_DATA_HOME", ".local/share")?.join("vault"))
}

/// What belongs to this machine and must not be copied to another.
pub fn state_dir() -> io::Result<PathBuf> {
    Ok(folder("LOCALAPPDATA", "Library/Application Support", "XDG_STATE_HOME", ".local/state")?.join("state"))
}

/// Asks for a password without showing it. Without a terminal, reads a line
/// of the standard input.
pub fn password(prompt: &str) -> io::Result<String> {
    let stdin = io::stdin();
    let terminal = stdin.is_terminal();
    let hidden = terminal.then(|| {
        eprint!("{prompt}: ");
        let _ = io::stderr().flush();
        HideTyping::begin()
    });
    let mut line = String::new();
    let result = stdin.lock().read_line(&mut line);
    if let Some(h) = hidden {
        drop(h?);
        eprintln!();
    }
    result?;
    line.truncate(line.trim_end_matches(['\r', '\n']).len());
    Ok(line)
}

/// Shows the typing again when dropped.
struct HideTyping {
    #[cfg(windows)]
    mode: u32,
}

#[cfg(unix)]
impl HideTyping {
    fn begin() -> io::Result<Self> {
        let ok = Command::new("stty").arg("-echo").status()?.success();
        if ok { Ok(HideTyping {}) } else { Err(io::Error::other("cannot hide the password in this terminal")) }
    }
}

#[cfg(unix)]
impl Drop for HideTyping {
    fn drop(&mut self) {
        let _ = Command::new("stty").arg("echo").status();
    }
}

#[cfg(windows)]
mod console {
    use std::ffi::c_void;
    #[link(name = "kernel32", kind = "raw-dylib")]
    unsafe extern "system" {
        pub fn GetStdHandle(which: u32) -> *mut c_void;
        pub fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
        pub fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
        pub fn SetHandleInformation(handle: *mut c_void, mask: u32, flags: u32) -> i32;
    }
    pub const INPUT: u32 = -10i32 as u32;
    pub const OUTPUT: u32 = -11i32 as u32;
    pub const ERROR: u32 = -12i32 as u32;
    pub const INHERIT: u32 = 1;
    pub const ECHO: u32 = 4;
}

#[cfg(windows)]
impl HideTyping {
    fn begin() -> io::Result<Self> {
        let mut mode = 0;
        // SAFETY: the handle is this process's own input and `mode` is valid.
        let ok = unsafe {
            let h = console::GetStdHandle(console::INPUT);
            console::GetConsoleMode(h, &mut mode) != 0 && console::SetConsoleMode(h, mode & !console::ECHO) != 0
        };
        if ok { Ok(HideTyping { mode }) } else { Err(io::Error::last_os_error()) }
    }
}

#[cfg(windows)]
impl Drop for HideTyping {
    fn drop(&mut self) {
        // SAFETY: puts back the mode read at the beginning.
        unsafe { console::SetConsoleMode(console::GetStdHandle(console::INPUT), self.mode) };
    }
}

/// Prepares a command to go on after this terminal closes.
pub fn detach(command: &mut Command) -> &mut Command {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
    #[cfg(windows)]
    {
        // Without this the new process would hold on to this program's output,
        // and whoever reads it would wait until the vault closes.
        for which in [console::INPUT, console::OUTPUT, console::ERROR] {
            // SAFETY: only removes a flag from this process's own handles.
            unsafe { console::SetHandleInformation(console::GetStdHandle(which), console::INHERIT, 0) };
        }
        // CREATE_NO_WINDOW and CREATE_NEW_PROCESS_GROUP.
        std::os::windows::process::CommandExt::creation_flags(command, 0x0800_0000 | 0x0000_0200);
    }
    command
}

/// Shows an address in the person's browser.
pub fn browse(address: &str) -> io::Result<()> {
    let (program, before): (_, &[&str]) = if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    let quiet = std::process::Stdio::null;
    let mut c = Command::new(program);
    c.args(before).arg(address).stdin(quiet()).stdout(quiet()).stderr(quiet());
    if c.status()?.success() { Ok(()) } else { Err(io::Error::other("no browser answered")) }
}

/// Stops other programs of the same user from reading this process's memory,
/// where the system allows it, and keeps it out of crash reports.
pub fn harden() {
    #[cfg(target_os = "linux")]
    {
        unsafe extern "C" {
            fn prctl(option: i32, ...) -> i32;
        }
        const PR_SET_DUMPABLE: i32 = 4;
        // SAFETY: this option takes one integer and touches no memory.
        unsafe { prctl(PR_SET_DUMPABLE, 0usize) };
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn random_is_not_constant() {
        let (mut a, mut b) = ([0; 32], [0; 32]);
        super::random(&mut a).unwrap();
        super::random(&mut b).unwrap();
        assert!(a != b && a != [0; 32]);
    }
}

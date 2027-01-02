//! The person's screen: whether there is one, and how to show a page on it.

#[cfg(all(unix, not(target_os = "macos")))]
use std::ffi::OsStr;
use std::ffi::OsString;
use std::process::{Command, Stdio};

/// The size of the small window.
pub const SIZE: (u32, u32) = (440, 420);

/// No output, no input, and no console flashing on the screen.
fn quiet(mut c: Command) -> Command {
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // CREATE_NO_WINDOW.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c
}

/// What another program answers.
fn said(program: &str, arguments: &[&str]) -> Option<String> {
    let mut c = quiet(Command::new(program));
    let o = c.args(arguments).stdout(Stdio::piped()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// The browser the person chose in the environment.
fn chosen() -> Option<OsString> {
    std::env::var_os("BROWSER").filter(|b| !b.is_empty())
}

/// What a program needs in its environment to appear on the person's screen.
/// Nothing means that there is no screen: a server, a container or a
/// connection from another computer.
pub fn screen() -> Option<Vec<(OsString, OsString)>> {
    let own: Vec<_> = std::env::vars_os().collect();
    if from_afar(&own) { None } else { here(&own) }
}

fn has(all: &[(OsString, OsString)], names: &[&str]) -> bool {
    all.iter().any(|(k, v)| !v.is_empty() && names.iter().any(|n| k == n))
}

fn from_afar(all: &[(OsString, OsString)]) -> bool {
    has(all, &["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"])
}

#[cfg(all(unix, not(target_os = "macos")))]
fn here(own: &[(OsString, OsString)]) -> Option<Vec<(OsString, OsString)>> {
    use std::os::unix::ffi::OsStrExt;
    const SCREEN: [&str; 2] = ["DISPLAY", "WAYLAND_DISPLAY"];
    // The last one is for copies kept in a repository.
    const REST: [&str; 5] =
        ["XAUTHORITY", "XDG_RUNTIME_DIR", "XDG_CURRENT_DESKTOP", "DBUS_SESSION_BUS_ADDRESS", "SSH_AUTH_SOCK"];
    if has(own, &SCREEN) {
        return Some(Vec::new());
    }
    // Some AIs start the bridge without these. They have them, though.
    let parent = std::fs::read(format!("/proc/{}/environ", std::os::unix::process::parent_id())).ok()?;
    let text = |b: &[u8]| OsStr::from_bytes(b).to_os_string();
    let mut all: Vec<_> = parent
        .split(|b| *b == 0)
        .filter_map(|l| l.iter().position(|b| *b == b'=').map(|i| (text(&l[..i]), text(&l[i + 1..]))))
        .collect();
    if from_afar(&all) || !has(&all, &SCREEN) {
        return None;
    }
    all.retain(|(k, _)| SCREEN.iter().chain(&REST).any(|n| k == n));
    Some(all)
}

#[cfg(target_os = "macos")]
fn here(_: &[(OsString, OsString)]) -> Option<Vec<(OsString, OsString)>> {
    // Aqua is the session of whoever sits at the computer.
    let desktop = || said("launchctl", &["managername"]).is_some_and(|n| n.trim() == "Aqua");
    (chosen().is_some() || desktop()).then(Vec::new)
}

#[cfg(windows)]
fn here(_: &[(OsString, OsString)]) -> Option<Vec<(OsString, OsString)>> {
    #[link(name = "kernel32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn GetCurrentProcessId() -> u32;
        fn ProcessIdToSessionId(process: u32, session: *mut u32) -> i32;
    }
    let mut session = 0;
    // SAFETY: `session` is valid for writing.
    let known = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) } != 0;
    // Services and remote connections live in session 0, which has no screen.
    (chosen().is_some() || (known && session != 0)).then(Vec::new)
}

/// Whether this browser can show a page in a small window of its own. All
/// those made from Chromium can.
fn small(name: &str) -> bool {
    let name = name.to_lowercase();
    ["chrom", "brave", "edge", "vivaldi"].iter().any(|n| name.contains(n))
}

fn in_window(mut c: Command, address: &str) -> Command {
    c.arg(format!("--app={address}")).arg(format!("--window-size={},{}", SIZE.0, SIZE.1));
    c
}

/// Shows the address in a tab of the person's browser.
pub(crate) fn tab(address: &str) -> Command {
    let (program, before): (_, &[&str]) = if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    let mut c = quiet(Command::new(program));
    c.args(before).arg(address);
    c
}

/// The ways to show an address on the person's screen, the best one first:
/// always their own browser, in a small window if it can.
pub fn ways(address: &str) -> Vec<Command> {
    if let Some(b) = chosen() {
        let c = quiet(Command::new(&b));
        let name = std::path::Path::new(&b).file_name().unwrap_or(&b).to_string_lossy().into_owned();
        return vec![if small(&name) {
            in_window(c, address)
        } else {
            let mut c = c;
            c.arg(address);
            c
        }];
    }
    let mut all: Vec<Command> = usual().into_iter().map(|c| in_window(quiet(c), address)).collect();
    all.push(tab(address));
    all
}

/// The usual browser, if it can show a small window.
#[cfg(all(unix, not(target_os = "macos")))]
fn usual() -> Vec<Command> {
    let Some(file) = said("xdg-settings", &["get", "default-web-browser"]) else { return Vec::new() };
    let id = file.trim().trim_end_matches(".desktop");
    if !small(id) {
        return Vec::new();
    }
    // `brave-browser` may be just `brave`.
    let short = id.split('-').next().filter(|s| *s != id);
    [Some(id), short].into_iter().flatten().map(Command::new).collect()
}

#[cfg(target_os = "macos")]
fn usual() -> Vec<Command> {
    let place = "com.apple.LaunchServices/com.apple.launchservices.secure";
    let id = said("defaults", &["read", place, "LSHandlers"]).and_then(|t| handler(&t).map(String::from));
    id.filter(|id| small(id))
        .map(|id| {
            let mut c = Command::new("open");
            c.args(["-n", "-b", &id, "--args"]);
            c
        })
        .into_iter()
        .collect()
}

/// Who opens web addresses, in the list macOS keeps.
#[cfg(any(test, target_os = "macos"))]
fn handler(list: &str) -> Option<&str> {
    let mut last = None;
    for line in list.lines().map(str::trim) {
        if let Some(id) = line.strip_prefix("LSHandlerRoleAll = ") {
            last = Some(id.trim_matches(['"', ';']));
        } else if line == "LSHandlerURLScheme = https;" {
            return last;
        }
    }
    None
}

#[cfg(windows)]
fn usual() -> Vec<Command> {
    let ask = |key: &str, value: &[&str]| said("reg", &[&["query", key], value].concat());
    let choice = r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice";
    let program = || {
        let id = ask(choice, &["/v", "ProgId"])?;
        let id = id.split_once("REG_SZ")?.1.trim();
        let command = ask(&format!(r"HKCR\{id}\shell\open\command"), &["/ve"])?;
        quoted(&command).filter(|p| small(p)).map(Command::new)
    };
    program().into_iter().collect()
}

/// The program in `(Default) REG_SZ "C:\...\chrome.exe" --flag "%1"`.
#[cfg(any(test, windows))]
fn quoted(answer: &str) -> Option<&str> {
    answer.split_once("REG_SZ")?.1.trim().strip_prefix('"')?.split_once('"').map(|(p, _)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usual_browser() {
        let list = "(\n  {\n    LSHandlerPreferredVersions = {\n      LSHandlerRoleAll = \"-\";\n    };\n    \
                    LSHandlerRoleAll = \"com.google.chrome\";\n    LSHandlerURLScheme = https;\n  },\n  {\n    \
                    LSHandlerRoleAll = \"com.apple.mail\";\n    LSHandlerURLScheme = mailto;\n  }\n)";
        assert_eq!(handler(list), Some("com.google.chrome"));
        assert_eq!(handler("(\n)"), None);
        let answer = "\r\nHKEY_CLASSES_ROOT\\X\r\n    (Default)    REG_SZ    \"C:\\Program Files\\B\\chrome.exe\" --single-argument %1\r\n";
        assert_eq!(quoted(answer), Some(r"C:\Program Files\B\chrome.exe"));
        for yes in ["google-chrome", "MSEdgeHTM", "com.brave.browser", "chromium"] {
            assert!(small(yes), "{yes}");
        }
        assert!(!small("firefox") && !small("org.mozilla.firefox") && !small("com.apple.safari"));
    }

    #[test]
    fn who_comes_from_another_computer_has_no_screen() {
        let v = |k: &str, v: &str| (OsString::from(k), OsString::from(v));
        assert!(from_afar(&[v("DISPLAY", ":0"), v("SSH_CONNECTION", "1.2.3.4 5 6.7.8.9 22")]));
        assert!(!from_afar(&[v("DISPLAY", ":0"), v("SSH_TTY", "")]));
    }
}

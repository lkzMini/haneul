//! Every name of ours that Windows or other programs get to see. None may be one of Smooth's, so both can be on one computer.
use smooth_core::ORIGIN;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

// Files, below the folders Windows has for them.
pub const EXE: &str = "haneul.exe";
pub const PROGRAMS: &str = r"Programs\Haneul";
pub const SHORTCUT: &str = r"Microsoft\Windows\Start Menu\Programs\Haneul.lnk";
pub const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Haneul";
/// The settings of Claude Code as they were before.
pub const CLAUDE_BEFORE: &str = "json.before-haneul";
/// What a status line of ours is told by. It must not hold the option of Smooth, which looks for its own anywhere in the line.
pub const CLAUDE_FLAG: &str = "--haneul-statusline";
/// In front of everything sealed on the disk.
pub const SEALED: &[u8] = b"Haneul sealed 1\n";

// Variables of the environment.
pub const HOME: &str = "HANEUL_HOME";
pub const SCREEN: &str = "HANEUL_SCREEN";
pub const TEST: &str = "HANEUL_TEST";
pub const CRASHES: &str = "HANEUL_CRASHES";
/// If it is set, `ctrl-win.txt` in the data folder says what became of Ctrl+Win.
pub const LOG: &str = "HANEUL_CTRL_WIN_LOG";

// Window classes, messages and marks on windows.
pub const SHELL: PCWSTR = w!("HaneulShell");
pub const HOST: PCWSTR = w!("HaneulShellHost");
pub const HOOK: PCWSTR = w!("HaneulShellHook");
pub const CALL: PCWSTR = w!("HaneulShellCall");
pub const EVERYTHING: PCWSTR = w!("Haneul.Everything");
pub const TASKS: &str = "HaneulTasks";
pub const REAL_TASKS: PCWSTR = w!("Haneul.Tasks");
pub const CLEAR: PCWSTR = w!("Haneul.Clear");

/// Each data folder has its own instance.
fn mutex_of(app: &str, folder: &str) -> HSTRING {
    let id = folder.to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    HSTRING::from(format!("Local\\{app}Shell-{id:016x}"))
}
pub fn mutex() -> HSTRING {
    mutex_of(smooth_core::APP, &crate::util::data_dir().to_string_lossy())
}

/// Whether Smooth is running. Only looks whether its window or its mutex is there, and touches neither. The mutex is there
/// first, but only known for the usual folder.
pub fn smooth_runs() -> bool {
    let folder = std::env::var("SMOOTH_HOME").unwrap_or_else(|_| format!(r"{}\{ORIGIN}", std::env::var("LOCALAPPDATA").unwrap_or_default()));
    unsafe { FindWindowW(w!("SmoothShellHost"), None).is_ok() || OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &mutex_of(ORIGIN, &folder)).map(|m| CloseHandle(m)).is_ok() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Threading::CreateMutexW;

    #[test]
    fn no_name_is_one_of_smooth() {
        let wide = [SHELL, HOST, HOOK, CALL, EVERYTHING, REAL_TASKS, CLEAR].map(|n| unsafe { n.to_string() }.unwrap());
        let plain = [EXE, PROGRAMS, SHORTCUT, UNINSTALL, CLAUDE_BEFORE, CLAUDE_FLAG, HOME, SCREEN, TEST, CRASHES, TASKS, smooth_core::APP].map(String::from);
        for n in wide.into_iter().chain(plain).chain([mutex().to_string(), String::from_utf8_lossy(SEALED).into()]) {
            assert!(!n.to_lowercase().contains("smooth") && n.to_lowercase().contains("haneul"), "{n}");
        }
        assert!(!CLAUDE_FLAG.contains("--claude-statusline"), "Smooth would take the line for its own");
    }
    /// The name is the one v0.7.1 of Smooth makes for that folder, with a made-up folder, so a running one does not matter.
    #[test]
    fn the_mutex_of_smooth_is_seen() {
        let name = mutex_of(ORIGIN, r"C:\Haneul\Test");
        let there = || unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &name).map(|m| CloseHandle(m)).is_ok() };
        assert!(name.to_string().starts_with(r"Local\SmoothShell-") && name == mutex_of(ORIGIN, r"c:\haneul\test") && !there());
        let m = unsafe { CreateMutexW(None, false, &name) }.unwrap();
        assert!(there());
        let _ = unsafe { CloseHandle(m) };
    }
}

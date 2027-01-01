//! What can go wrong in Noren: a number that never changes, where it was, what happened, what to try.
//! These words are all the problem log ever says (see `problems.rs`). Never a name, a path or how much somebody has.
pub const APP: &str = "Noren";
/// Noren's own source files, the only names an entry may give as its place. A test compares them with the folders in `SOURCES`.
pub const FILES: &[&str] = &["access.rs", "weather.rs", "apps.rs", "bar.rs", "button.rs", "cloth.rs", "date.rs", "disk.rs", "door.rs", "ear.rs", "find.rs", "gfx.rs", "home.rs", "hook.rs", "installed.rs", "jumps.rs", "early.rs", "kept.rs", "kin.rs", "launch.rs", "logo.rs", "main.rs", "menu.rs", "motion.rs", "music.rs", "names.rs", "names_test.rs", "pages.rs", "paper.rs", "path.rs", "problem_list.rs", "peek.rs", "problems.rs", "problems_test.rs", "recent.rs", "setup.rs", "shots.rs", "signs.rs", "sign.rs", "speak.rs", "sums.rs", "theirs.rs", "theme.rs", "tongue.rs", "update.rs", "update_tests.rs", "wall.rs", "welcome.rs", "who.rs", "words.rs", "words_list.rs"];
#[cfg(test)]
pub const SOURCES: &[&str] = &["src", "../shared"];

crate::problems! {
    Crash = 1, "Inside Noren", "Something failed that shouldn't have.", "If it keeps happening, copy the report and send it to whoever helps you with Noren.";
    ClosedUnexpectedly = 2, "The last time Noren ran", "It ended without closing. It crashed, or it was ended from outside, in Task Manager for example.", "If it keeps happening, look for other entries around the same time.";
    Page = 5, "Noren's window", "It couldn't be opened.", "Restart the PC.";
    GaveUp = 10, "Keeping Noren running", "It ended or hung three times in two minutes, so it left the Windows key to Windows.", "Look for other entries around the same time.";
    BarGaveUp = 17, "The taskbar", "It ended or hung three times in two minutes, so Windows' own came back.", "Look for other entries around the same time.";
    BarEnded = 18, "The taskbar", "It ended or hung once and was started again.", "If it keeps happening, switch it off in the settings.";
    Hook = 11, "The Windows key", "Windows didn't let Noren listen for it.", "End Noren and start it again.";
    Start = 12, "Starting a program", "Windows couldn't start it.", "Check that it is still installed.";
    Pins = 13, "Pinned programs", "They couldn't be saved.", "Check that the drive isn't full.";
    Power = 14, "Lock, sleep, restart or shut down", "Windows refused.", "Use Ctrl + Alt + Delete.";
    SignIn = 15, "Starting with Windows", "The entry couldn't be changed.", "Try again.";
    Names = 16, "Finding files", "The list of their names couldn't be used.", "Close Noren's menu and type again. If it stays like this, end Noren and start it again.";
    Clipboard = 21, "Copying the report", "Windows' clipboard didn't work.", "Try again. Another program may have been using it.";
}

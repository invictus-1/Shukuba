//! What can go wrong in Kaidō: a number that never changes, where it was, what happened, what to try.
//! These words are all the problem log ever says (see `problems.rs`). Never a name, a path or how much somebody has.
pub const APP: &str = "Kaidō";
/// Kaidō's own source files, the only names an entry may give as its place. A test compares them with the folders in `SOURCES`.
pub const FILES: &[&str] = &["app.rs", "bin.rs", "room.rs", "room_test.rs", "catch.rs", "clip.rs", "courier.rs", "courier_test.rs", "details_test.rs", "deep.rs", "doorway.rs", "drag.rs", "ear.rs", "early.rs", "logos.rs", "mark.rs", "tabs.rs", "pair.rs", "many.rs", "write.rs", "panel.rs", "pins.rs", "wide.rs", "columns.rs", "held.rs", "carry.rs", "double.rs", "twins.rs", "grown.rs", "scenes.rs", "heed.rs", "left.rs", "round_test.rs", "more_test.rs", "cards.rs", "counts.rs", "palette.rs", "updates.rs", "updates_test.rs", "update.rs", "update_tests.rs", "pair_test.rs", "theme.rs", "saveas.rs", "savebar.rs", "setup.rs", "access.rs", "speak.rs", "snaps.rs", "view.rs", "veil.rs", "draw.rs", "facts.rs", "papers.rs", "hover.rs", "props.rs", "gfx.rs", "helper.rs", "hunt.rs", "journey.rs", "known.rs", "lasso.rs", "side.rs", "like.rs", "list.rs", "menu.rs", "menu_test.rs", "look.rs", "names.rs", "kept.rs", "names_test.rs", "others.rs", "kin.rs", "ntfs.rs", "main.rs", "path.rs", "pics.rs", "place.rs", "problem_list.rs", "problems.rs", "problems_test.rs", "rise.rs", "safe.rs", "safe_test.rs", "shift.rs", "meet.rs", "shots.rs", "space.rs", "speed_test.rs", "words.rs", "words_list.rs", "work.rs"];
#[cfg(test)]
pub const SOURCES: &[&str] = &["src", "../shared"];

crate::problems! {
    Crash = 1, "Inside Kaidō", "Something failed that shouldn't have.", "If it keeps happening, copy the report and send it to whoever helps you with Kaidō.";
    ClosedUnexpectedly = 2, "The last time Kaidō was open", "It ended without closing. It crashed, or it was ended from outside, in Task Manager for example.", "If it keeps happening, look for other entries around the same time.";
    Page = 5, "Kaidō's window", "It couldn't be opened.", "Restart the PC.";
    Look = 10, "Opening a folder", "Windows couldn't read it.", "Check that its drive is connected.";
    Away = 11, "Deleting", "Something couldn't be put into Kaidō's bin. It stayed where it was.", "It may be open in another program. Close that and try again.";
    Back = 12, "Putting something back", "It couldn't be put back. It is still in Kaidō's bin.", "Check that the folder it came from is still there.";
    Free = 13, "Freeing space", "Some files couldn't be deleted for good.", "Kaidō tries again the next time it starts.";
    Shift = 14, "Renaming, moving or a new folder", "Windows didn't do it. Everything stayed as it was.", "It may be open in another program. Close that and try again.";
    Space = 15, "Reading a drive directly", "The drive's table couldn't be read, so Kaidō went through the folders. Nothing was changed.", "Nothing to do. The count is right, it only took longer.";
    Place = 16, "In Explorer's place", "Kaidō didn't open three times in two minutes, so it gave folders back to Explorer.", "Look for other entries around the same time. Under Settings you can switch it back on.";
    Update = 17, "In Explorer's place", "Windows no longer sent folders to Kaidō. An update may have changed that, or another program. Explorer has them again.", "Under Settings you can try it again. If it doesn't stay on, copy the report and send it to whoever helps you with Kaidō.";
    Names = 18, "Search on all drives", "The names on a drive couldn't be read or kept. Nothing on the drive was changed.", "Check that the drive is connected and that there is room on C:, then open the search again.";
    Carry = 19, "Copying, or moving to another drive", "Not everything could be copied. The originals stayed where they were.", "Check that both drives are connected and that nothing in there is open, then press “Go on” in Kaidō.";
    Shell = 20, "Opening a file", "Windows couldn't open it.", "Check that there is a program for this kind of file.";
    Clipboard = 21, "Copying the report", "Windows' clipboard didn't work.", "Try again. Another program may have been using it.";
    Others = 22, "The menu of the right button", "Something another program puts there didn't answer, so its lines are missing. Kaidō itself was never touched by it.", "Open the menu again. If it stays that way, one of the programs you installed last may be the cause.";
    Pictures = 23, "Pictures of videos and the like", "What Windows uses to make one of them failed or took too long. That file only shows its sign. Kaidō itself was never touched by it.", "Nothing to do. If many are missing, press F5. The videos themselves may be damaged.";
    Window = 24, "In Explorer's place", "Kaidō showed the folder, but Explorer's own window didn't close.", "Close that window. If it keeps happening, copy the report and send it to whoever helps you with Kaidō.";
    UpdateCheck = 26, "Checking for updates", "GitHub couldn't be asked, or its answer couldn't be read.", "Check the internet connection, then try again later.";
    UpdateGet = 27, "Getting a newer Kaidō", "Its setup couldn't be downloaded, or it wasn't signed by the suite's key. Nothing was changed.", "Try again later under Settings, Updates.";
    Slow = 25, "In Explorer's place", "Kaidō was too busy to take a folder in time, so Explorer kept it.", "Open the folder again. If it keeps happening, copy the report and send it to whoever helps you with Kaidō.";
}

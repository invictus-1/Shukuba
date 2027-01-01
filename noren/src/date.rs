//! How the date is written under the clock of our taskbar: in words, in the numbers of other countries, or as Windows has it.
use crate::words::{lang, Lang};
use windows_sys::Win32::{Foundation::SYSTEMTIME, Globalization::{GetDateFormatEx, DATE_SHORTDATE}, System::SystemInformation::GetLocalTime};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Day { Words, Year, Comma, Windows, Us2, Us4, Day2, Day4, Dots, Dashes, Iso, Slashes }
impl Day {
    pub const ALL: [Day; 12] = [Day::Words, Day::Year, Day::Comma, Day::Windows, Day::Us2, Day::Us4, Day::Day2, Day::Day4, Day::Dots, Day::Dashes, Day::Iso, Day::Slashes];
    /// Its name in the settings' file. It may never change.
    pub fn line(self) -> &'static str { match self { Day::Words => "words", Day::Year => "year", Day::Comma => "comma", Day::Windows => "windows", Day::Us2 => "us2", Day::Us4 => "us4", Day::Day2 => "day2", Day::Day4 => "day4", Day::Dots => "dots", Day::Dashes => "dashes", Day::Iso => "iso", Day::Slashes => "slashes" } }
    /// From the settings. Up to 1.1.8 there was only `year=`, and it goes on meaning the same.
    pub fn of(set: &str) -> Day { let said = |k: &str| set.lines().find_map(|l| l.strip_prefix(k)).unwrap_or_default().trim(); Day::ALL.into_iter().find(|d| d.line() == said("date=")).unwrap_or(if said("year=") == "1" { Day::Year } else { Day::Words }) }
    /// Whether it has no weekday of its own.
    pub fn numbers(self) -> bool { !matches!(self, Day::Words | Day::Year | Day::Comma) }
    fn form(self, l: Lang) -> Option<&'static str> { use Lang::*; Some(match (self, l) {
        (Day::Words, En) => "ddd d MMM", (Day::Words, Ja | Zh) => "M月d日 ddd", (Day::Words, Ko) => "M월 d일 ddd", (Day::Words, _) => "ddd d. MMM",
        (Day::Year, En) => "ddd d MMM yyyy", (Day::Year, Ja | Zh) => "yyyy年M月d日 ddd", (Day::Year, Ko) => "yyyy년 M월 d일 ddd", (Day::Year, _) => "ddd d. MMM yyyy",
        (Day::Comma, Ja | Zh) => "yyyy年M月d日(ddd)", (Day::Comma, Ko) => "yyyy년 M월 d일(ddd)", (Day::Comma, _) => "ddd, MMM d, yyyy",
        (Day::Windows, _) => return None, (Day::Us2, _) => "M/d/yy", (Day::Us4, _) => "M/d/yyyy", (Day::Day2, _) => "dd/MM/yy", (Day::Day4, _) => "dd/MM/yyyy", (Day::Dots, _) => "dd.MM.yyyy", (Day::Dashes, _) => "dd-MM-yyyy", (Day::Iso, _) => "yyyy-MM-dd", (Day::Slashes, _) => "yyyy/MM/dd" }) }
    /// The date in this way, in the language Noren speaks. `week`: with the weekday, where it has none.
    pub fn write(self, t: &SYSTEMTIME, week: bool) -> String {
        let s = form(t, self.form(lang())); if !week || !self.numbers() { return s; } let w = form(t, Some("ddd")); /* Somebody's own way in Windows may have it already. */ if s.contains(&w) { s } else if matches!(lang(), Lang::Ja | Lang::Zh | Lang::Ko) { format!("{s} {w}") } else { format!("{w} {s}") }
    }
}
fn form(t: &SYSTEMTIME, f: Option<&str>) -> String { let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>(); let (l, f) = (w(lang().locale()), f.map(w)); let mut b = [0u16; 120];
    // Without a form: the short date of the person's own region, with what they changed in it.
    let n = unsafe { match &f { Some(f) => GetDateFormatEx(l.as_ptr(), 0, t, f.as_ptr(), b.as_mut_ptr(), 120, std::ptr::null()), None => GetDateFormatEx(std::ptr::null(), DATE_SHORTDATE, t, std::ptr::null(), b.as_mut_ptr(), 120, std::ptr::null()) } }; String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]) }
pub fn today() -> SYSTEMTIME { unsafe { let mut t = std::mem::zeroed(); GetLocalTime(&mut t); t } }
/// For a screen reader: 1/2/27 says nobody which is the month.
pub fn spoken(t: &SYSTEMTIME) -> String { form(t, Some(match lang() { Lang::En => "dddd d MMMM yyyy", Lang::Ja | Lang::Zh => "yyyy年M月d日 dddd", Lang::Ko => "yyyy년 M월 d일 dddd", Lang::Es => "dddd d 'de' MMMM 'de' yyyy", _ => "dddd, d. MMMM yyyy" })) }
/// The day the choices are shown with: today. Up to the twelfth of a month nobody could tell day and month apart, then it is the last day of the year.
pub fn sample(mut t: SYSTEMTIME) -> SYSTEMTIME { if t.wDay <= 12 { (t.wDay, t.wMonth) = (31, 12); } t }

#[cfg(test)]
mod tests {
    use super::*; use crate::words;
    fn at(y: u16, m: u16, d: u16) -> SYSTEMTIME { let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() }; (t.wYear, t.wMonth, t.wDay) = (y, m, d); t }
    #[test]
    fn every_way_to_write_a_date() {
        let t = at(2026, 12, 31); let all = |t: &SYSTEMTIME, week| Day::ALL.into_iter().filter(|d| *d != Day::Windows).map(|d| d.write(t, week)).collect::<Vec<_>>();
        words::set(Lang::En); assert_eq!(all(&t, false), ["Thu 31 Dec", "Thu 31 Dec 2026", "Thu, Dec 31, 2026", "12/31/26", "12/31/2026", "31/12/26", "31/12/2026", "31.12.2026", "31-12-2026", "2026-12-31", "2026/12/31"]);
        assert_eq!(all(&at(2027, 1, 2), true), ["Sat 2 Jan", "Sat 2 Jan 2027", "Sat, Jan 2, 2027", "Sat 1/2/27", "Sat 1/2/2027", "Sat 02/01/27", "Sat 02/01/2027", "Sat 02.01.2027", "Sat 02-01-2027", "Sat 2027-01-02", "Sat 2027/01/02"]); assert_eq!(spoken(&at(2027, 1, 2)), "Saturday 2 January 2027");
        for l in Lang::ALL { words::set(l); let v = all(&t, true); println!("{} | {} | {}", v.join(" | "), Day::Windows.write(&t, true), spoken(&t)); for s in &v[1..] { assert!(s.contains("26") && s.contains("31") && s.chars().count() <= 20, "{s}"); } let mut w = v.clone(); w.sort(); w.dedup(); assert_eq!(w.len(), v.len(), "{v:?}"); assert!(!Day::Windows.write(&t, false).is_empty() && spoken(&t).contains("2026")); }
        words::set(Lang::De); assert_eq!(Day::Year.write(&t, true), "Do 31. Dez 2026"); words::set(Lang::Ja); assert_eq!(Day::Year.write(&t, true), "2026年12月31日 木"); assert_eq!(Day::Iso.write(&t, true), "2026-12-31 木"); words::set(Lang::En);
    }
    #[test]
    fn who_had_the_year_keeps_it() {
        for (s, d) in [("", Day::Words), ("year=0\n", Day::Words), ("seconds=1\nyear=1\nmusic=1", Day::Year), ("year=1\ndate=words", Day::Words), ("year=0\ndate=iso\r\n", Day::Iso), ("year=1\ndate=from a newer one", Day::Year)] { assert_eq!(Day::of(s), d, "{s}"); } for d in Day::ALL { assert_eq!(Day::of(&format!("date={}", d.line())), d); }
        assert_eq!((sample(at(2027, 1, 1)).wMonth, sample(at(2027, 1, 1)).wDay), (12, 31)); assert_eq!((sample(at(2027, 1, 13)).wMonth, sample(at(2027, 1, 13)).wDay), (1, 13));
    }
}

//! What Noren says, in the language of whoever reads it. The English text is the key; a missing translation stays English.
//! `lang/*.json` hold the rest, `build.rs` puts them in the program, `src/words_list.rs` finds every key and checks them.
//!
//! In a key, `{n}` is a place to fill, and what follows `||` is a hint for translators that nobody sees.
use std::{fmt::{Display, Write}, sync::OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang { En, De, Es, Ru, Zh, Ja, Ko, #[cfg(test)] /** Made up, for tests of the room: every text 40 % longer. */ Long }

impl Lang {
    /// As Settings lists them.
    pub const ALL: [Lang; 7] = [Lang::En, Lang::De, Lang::Es, Lang::Ru, Lang::Zh, Lang::Ja, Lang::Ko];
    pub fn tag(self) -> &'static str { match self { Lang::En => "en", Lang::De => "de", Lang::Es => "es", Lang::Ru => "ru", Lang::Zh => "zh", Lang::Ja => "ja", Lang::Ko => "ko", #[cfg(test)] Lang::Long => "long" } }
    /// Its own name, the same in every language.
    pub fn name(self) -> &'static str { match self { Lang::En => "English", Lang::De => "Deutsch", Lang::Es => "Español", Lang::Ru => "Русский", Lang::Zh => "中文", Lang::Ja => "日本語", Lang::Ko => "한국어", #[cfg(test)] Lang::Long => "Long" } }
    /// `de`, `de-AT` or `zh_Hans_CN`. None if Noren doesn't speak it.
    pub fn from_tag(tag: &str) -> Option<Lang> { let first = tag.trim().split(['-', '_', '.']).next().unwrap_or(""); Lang::ALL.into_iter().find(|l| l.tag().eq_ignore_ascii_case(first)) }
    /// The language Windows itself is shown in.
    pub fn from_windows() -> Lang { Lang::from_id(unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() }) }
    /// The lower ten bits are the language, the others where it is spoken.
    fn from_id(id: u16) -> Lang { match id & 0x3ff { 0x07 => Lang::De, 0x0a => Lang::Es, 0x19 => Lang::Ru, 0x04 => Lang::Zh, 0x11 => Lang::Ja, 0x12 => Lang::Ko, _ => Lang::En } }
    /// How many forms a counted thing has, and which one belongs to `n`.
    pub fn forms(self) -> usize { match self { Lang::Ru => 3, Lang::Zh | Lang::Ja | Lang::Ko => 1, _ => 2 } }
    fn form(self, n: u64) -> usize {
        match self {
            Lang::Ru if n % 10 == 1 && n % 100 != 11 => 0,
            Lang::Ru if (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100)) => 1,
            Lang::Ru => 2,
            Lang::Zh | Lang::Ja | Lang::Ko => 0,
            _ => (n != 1) as usize,
        }
    }
    /// For letters that several languages share, and for dates.
    pub fn locale(self) -> &'static str { match self { Lang::De => "de-DE", Lang::Es => "es-ES", Lang::Ru => "ru-RU", Lang::Zh => "zh-CN", Lang::Ja => "ja-JP", Lang::Ko => "ko-KR", _ => "en-US" } }
}

#[cfg(not(test))]
mod now {
    use super::Lang;
    use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
    static NOW: AtomicU8 = AtomicU8::new(0);
    pub fn set(l: Lang) { NOW.store(l as u8, Relaxed); }
    pub fn lang() -> Lang { Lang::ALL[NOW.load(Relaxed) as usize % Lang::ALL.len()] }
}
/// Tests run side by side, so each has its own.
#[cfg(test)]
mod now {
    use super::Lang;
    use std::cell::Cell;
    thread_local!(static NOW: Cell<Lang> = const { Cell::new(Lang::En) });
    pub fn set(l: Lang) { NOW.set(l); }
    pub fn lang() -> Lang { NOW.get() }
}
pub use now::{lang, set};

/// What somebody chose in the settings. None: like Windows.
pub fn chosen() -> Option<Lang> { (CHOICE.load(Relaxed) as usize).checked_sub(1).map(|i| Lang::ALL[i]) }
/// Its place in `Lang::ALL` plus one. 0: like Windows.
static CHOICE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0); use std::sync::atomic::Ordering::Relaxed;
/// The language that was chosen, or else the one of Windows. In tests Windows always speaks English. Who calls it keeps it, in `set.txt`.
pub fn choose(l: Option<Lang>) { CHOICE.store(l.and_then(|l| Lang::ALL.iter().position(|a| *a == l)).map_or(0, |i| i as u8 + 1), Relaxed); set(l.unwrap_or_else(|| if cfg!(test) { Lang::En } else { Lang::from_windows() })); }
/// The line of `set.txt`.
pub fn line() -> String { format!("language={}\n", chosen().map_or("", |l| l.tag())) }
pub fn load(set: &str) { choose(set.lines().find_map(|l| l.strip_prefix("language=")).and_then(Lang::from_tag)); }
/// A large number, as the language writes it.
pub fn number(n: u64) -> String { let s = n.to_string(); let gap = match lang() { Lang::De | Lang::Es => '.', Lang::Ru => '\u{a0}', _ => ',' }; let mut o = String::new(); for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { o.push(gap); } o.push(c); } o }

/// Every key, one after the other in order, and the texts of each language in the same order. `\u{1}` is between forms for counting.
static KEYS: &str = include_str!(concat!(env!("OUT_DIR"), "/words.keys"));
static TEXTS: [&str; Lang::ALL.len()] = [
    include_str!(concat!(env!("OUT_DIR"), "/words.en")), include_str!(concat!(env!("OUT_DIR"), "/words.de")), include_str!(concat!(env!("OUT_DIR"), "/words.es")), include_str!(concat!(env!("OUT_DIR"), "/words.ru")),
    include_str!(concat!(env!("OUT_DIR"), "/words.zh")), include_str!(concat!(env!("OUT_DIR"), "/words.ja")), include_str!(concat!(env!("OUT_DIR"), "/words.ko")),
];
fn find(l: Lang, key: &str) -> Option<&'static str> {
    // Each is taken apart when it is first needed.
    static ORDER: OnceLock<Vec<&str>> = OnceLock::new();
    static TABLES: [OnceLock<Vec<&str>>; Lang::ALL.len()] = [const { OnceLock::new() }; Lang::ALL.len()];
    let i = ORDER.get_or_init(|| KEYS.split('\0').collect()).binary_search(&key).ok()?;
    TABLES[l as usize].get_or_init(|| TEXTS[l as usize].split('\0').collect()).get(i).copied().filter(|s| !s.is_empty())
}

/// What is shown of a key in English.
fn plain(key: &str) -> &str { key.split_once("||").map_or(key, |k| k.0) }
/// Marks a text that is translated later, where it is shown. So the list of all of them has it.
pub const fn key(text: &'static str) -> &'static str { text }
pub fn tr(key: &'static str) -> &'static str { tr_in(lang(), key) }
fn tr_in(l: Lang, key: &'static str) -> &'static str {
    #[cfg(test)]
    if l == Lang::Long { return long(plain(key)); }
    if l == Lang::En { return plain(key); }
    find(l, key).unwrap_or(plain(key))
}
/// The places are filled with `fill!("Go to line {l}", l = 3)`.
pub fn fill(key: &'static str, with: &[(&str, &dyn Display)]) -> String { put(tr(key), with) }
#[macro_export]
macro_rules! fill { ($key:literal $(, $name:ident = $value:expr)* $(,)?) => { $crate::words::fill($key, &[$((stringify!($name), &$value as &dyn std::fmt::Display)),*]) }; }
/// `count!("{n} pages", 3)`: `{n}` is the number, and the form fits it.
pub fn count(key: &'static str, n: u64, with: &[(&str, &dyn Display)]) -> String {
    let l = lang(); let shown = number(n);
    let english = || find(Lang::En, key).and_then(|f| f.split('\u{1}').nth(Lang::En.form(n))).unwrap_or_else(|| plain(key));
    #[cfg(test)]
    if l == Lang::Long { let mut all = with.to_vec(); all.push(("n", &shown)); return put(long(english()), &all); }
    let text = if l == Lang::En { english() } else { find(l, key).map_or_else(english, |f| { let mut v = f.split('\u{1}'); let last = f.rsplit('\u{1}').next().unwrap_or(f); v.nth(l.form(n)).unwrap_or(last) }) };
    let mut all = with.to_vec();
    all.push(("n", &shown));
    put(text, &all)
}
#[macro_export]
macro_rules! count { ($key:literal, $n:expr $(, $name:ident = $value:expr)* $(,)?) => { $crate::words::count($key, $n as u64, &[$((stringify!($name), &$value as &dyn std::fmt::Display)),*]) }; }
/// Fills the places of a text. What is put in is never looked at again: a file may be called `{n}`.
fn put(text: &str, with: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(text.len() + 32);
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out += &rest[..at];
        rest = &rest[at..];
        match rest.find('}').and_then(|end| Some((end, with.iter().find(|w| w.0 == &rest[1..end])?))) {
            Some((end, w)) => { let _ = write!(out, "{}", w.1); rest = &rest[end + 1..]; }
            None => { out.push('{'); rest = &rest[1..]; }
        }
    }
    out + rest
}
/// Whether this text is that key's, in any language: for code that has to know what it was told or how it called a tab.
pub fn is(said: &str, key: &'static str) -> bool { Lang::ALL.into_iter().any(|l| tr_in(l, key) == said) }
/// A shortcut as the keys are called on that language's keyboard: Strg P.
pub fn keys(shortcut: &str) -> String {
    if lang() == Lang::En { return shortcut.into(); }
    shortcut.split(' ').map(|k| match k { "Ctrl" => tr("Ctrl||key"), "Shift" => tr("Shift||key"), "Enter" => tr("Enter||key"), "Esc" => tr("Esc||key"), k => k }).collect::<Vec<_>>().join(" ")
}

/// Made up: 40 % longer, with the places as they are.
#[cfg(test)]
fn long(text: &str) -> &'static str {
    use std::{collections::HashMap, sync::Mutex};
    static MADE: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    made.get_or_insert_default().entry(text.into()).or_insert_with(|| {
        // In words of a usual length, and before the last sign, so it still ends like a sentence.
        let tail: String = "xxxxxx ".chars().cycle().take((text.chars().count() * 2).div_ceil(5)).collect();
        let cut = text.trim_end_matches(['.', '?', ':', '!']).len();
        Box::leak(format!("{}{}{}", &text[..cut], tail.trim_end(), &text[cut..]).into_boxed_str())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_choice_is_kept() { for l in Lang::ALL { choose(Some(l)); let s = line(); choose(None); assert_eq!((chosen(), lang()), (None, Lang::En)); load(&format!("key=1\n{s}look=Hall\n")); assert_eq!((chosen(), lang()), (Some(l), l)); } for s in ["", "language=\n", "language=klingon\n"] { load(s); assert_eq!((chosen(), lang()), (None, Lang::En)); } }
    #[test]
    fn languages_are_found() {
        for (tag, l) in [("de-AT", Some(Lang::De)), ("zh-TW", Some(Lang::Zh)), ("zh_Hans_CN", Some(Lang::Zh)), ("KO", Some(Lang::Ko)), ("en-GB", Some(Lang::En)), ("pt-BR", None), ("", None), ("deu", None)] { assert_eq!(Lang::from_tag(tag), l, "{tag}"); }
        // de-AT, es-MX, zh-TW, pt-BR and fr-FR among them.
        for (id, l) in [(0x0409, Lang::En), (0x0c07, Lang::De), (0x080a, Lang::Es), (0x0419, Lang::Ru), (0x0804, Lang::Zh), (0x0404, Lang::Zh), (0x0411, Lang::Ja), (0x0412, Lang::Ko), (0x0416, Lang::En), (0x040c, Lang::En)] { assert_eq!(Lang::from_id(id), l, "{id:x}"); }
    }
    #[test]
    fn counting() {
        assert_eq!([1, 21, 101, 2, 4, 22, 0, 5, 11, 12, 14, 111, 112].map(|n| Lang::Ru.form(n)), [0, 0, 0, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2]);
        assert_eq!([0, 1, 2].map(|n| Lang::De.form(n)), [1, 0, 1]);
        assert_eq!([0, 1, 2].map(|n| Lang::Ja.form(n)), [0, 0, 0]);
        assert_eq!((count!("{n} more apps", 1), count!("{n} more apps", 2)), ("1 more app".into(), "2 more apps".into()));
        set(Lang::Ru);
        assert_eq!([1, 2, 5].map(|n| count!("{n} more apps", n)), [1, 2, 5].map(|n| find(Lang::Ru, "{n} more apps").unwrap().split('\u{1}').nth([0, 1, 2][[1, 2, 5].iter().position(|x| *x == n).unwrap()]).unwrap().replace("{n}", &n.to_string())));
    }
    #[test]
    fn places_are_filled_once() {
        assert_eq!(put("{a} of {b}, {c}", &[("a", &"{b}"), ("b", &2)]), "{b} of 2, {c}");
        assert_eq!(put("100 { {}", &[]), "100 { {}");
        assert_eq!((tr("No such text||made up"), fill("No such {a}||made up", &[("a", &1)])), ("No such text", "No such 1".into()));
    }
    #[test]
    fn keys_have_their_own_names() { assert_eq!(keys("Ctrl Shift Enter"), "Ctrl Shift Enter"); set(Lang::De); assert_eq!((keys("Ctrl Shift P"), keys("F2")), ("Strg Umschalt P".into(), "F2".into())); }
    #[test]
    fn numbers() { assert_eq!((number(1234567), number(999)), ("1,234,567".into(), "999".into())); set(Lang::De); assert_eq!(number(1234567), "1.234.567"); set(Lang::Ru); assert_eq!(number(1234567), "1\u{a0}234\u{a0}567"); }
    #[test]
    fn a_long_language_for_tests() {
        set(Lang::Long);
        let t = fill!("{n} isn't where it was.", n = "a very long name");
        assert!(t.starts_with("a very long name isn't where") && t.len() > 35, "{t}");
    }
}

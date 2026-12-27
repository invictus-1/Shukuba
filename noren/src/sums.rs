//! Works out what is typed in the search line. Only real sums: "7-zip" or "2026" are left to the search.

/// What was understood, and what comes out. None if it isn't a sum.
pub fn solve(s: &str) -> Option<(String, String)> {
    let s = s.trim().trim_end_matches('=').trim_end(); if s.len() > 200 || !s.chars().any(|c| c.is_ascii_digit()) { return None; }
    let (v, comma) = cut(s)?; if !v.iter().any(|t| matches!(t, T::Op(_) | T::Root)) { return None; }
    let mut p = P { v: &v, i: 0, deep: 0 }; let n = p.sum()?; if p.i != v.len() { return None; }
    let show = |x: f64| { let t = number(x); if comma { t.replace('.', ",") } else { t } };
    let mut said = String::new(); for (i, t) in v.iter().enumerate() { match t {
        T::Num(x) => said.push_str(&show(*x)), T::Open => said.push('('), T::Shut => said.push(')'), T::Percent => said.push('%'), T::Root => said.push('√'),
        T::Op('-') if i == 0 || matches!(v[i - 1], T::Op(_) | T::Open | T::Root) => said.push('−'), T::Op('^') => said.push('^'), T::Op(c) => { said.push(' '); said.push(match c { '*' => '×', '/' => '÷', '-' => '−', c => *c }); said.push(' '); } } }
    // Divided by nothing, or too large.
    if !n.is_finite() { return None; } Some((said, show(n)))
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum T { Num(f64), Op(char), Open, Shut, Percent, Root }
/// Into its parts. The second one says whether a comma is where others write a point.
fn cut(s: &str) -> Option<(Vec<T>, bool)> {
    let c: Vec<char> = s.chars().collect(); let mut v = vec![]; let mut i = 0; let mut comma = false;
    while i < c.len() { match c[i] {
        ' ' | '\u{a0}' => i += 1, '0'..='9' | '.' | ',' => { let a = i; while i < c.len() && matches!(c[i], '0'..='9' | '.' | ',') { i += 1; } let (n, k) = read(&c[a..i].iter().collect::<String>())?; comma |= k; v.push(T::Num(n)); }
        '+' => { v.push(T::Op('+')); i += 1; } '-' | '−' | '–' => { v.push(T::Op('-')); i += 1; } '*' | '×' | '·' => { if c.get(i + 1) == Some(&'*') { v.push(T::Op('^')); i += 1; } else { v.push(T::Op('*')); } i += 1; } '/' | '÷' | ':' => { v.push(T::Op('/')); i += 1; } '^' => { v.push(T::Op('^')); i += 1; }
        'x' | 'X' if matches!(v.last(), Some(T::Num(_) | T::Shut | T::Percent)) => { v.push(T::Op('*')); i += 1; }
        '(' => { if matches!(v.last(), Some(T::Num(_) | T::Shut)) { v.push(T::Op('*')); } v.push(T::Open); i += 1; } ')' => { v.push(T::Shut); i += 1; } '%' => { v.push(T::Percent); i += 1; } '√' => { v.push(T::Root); i += 1; }
        's' | 'S' if c[i..].iter().take(4).collect::<String>().eq_ignore_ascii_case("sqrt") => { v.push(T::Root); i += 4; } _ => return None,
    } } Some((v, comma))
}
/// A number with points and commas. One comma with exactly three digits behind it parts thousands, as in 1,000: what was understood is always shown.
fn read(s: &str) -> Option<(f64, bool)> {
    let (points, commas) = (s.matches('.').count(), s.matches(',').count()); let groups = |c: char| { let mut p = s.split(c); let a = p.next().unwrap_or(""); !a.is_empty() && a != "0" && a.len() <= 3 && p.all(|x| x.len() == 3) };
    let (t, comma) = match (points, commas) {
        (_, 0) if points <= 1 => (s.to_string(), false), (0, 1) => if groups(',') { (s.replace(',', ""), false) } else { (s.replace(',', "."), true) },
        (0, _) => { if !groups(',') { return None; } (s.replace(',', ""), false) } (_, 0) => { if !groups('.') { return None; } (s.replace('.', ""), true) }
        // Both: the last one is where the parts begin.
        _ => { let (a, b) = if s.rfind('.') > s.rfind(',') { (',', '.') } else { ('.', ',') }; let (x, y) = s.rsplit_once(b)?; if x.contains(b) || y.contains(a) || x.split(a).skip(1).any(|g| g.len() != 3) { return None; } (format!("{}.{y}", x.replace(a, "")), b == ',') }
    };
    if !t.chars().any(|c| c.is_ascii_digit()) { return None; } t.parse().ok().map(|n| (n, comma))
}
/// Fifteen digits are right, more would be made up. 0.1 + 0.2 is 0.3.
fn number(x: f64) -> String {
    if x == 0.0 { return "0".into(); } let a = x.abs(); if !(1e-9..1e15).contains(&a) { return format!("{x:.9e}").split_once('e').map(|(m, e)| format!("{} × 10^{e}", m.trim_end_matches('0').trim_end_matches('.'))).unwrap_or_default(); }
    let digits = (14 - a.log10().floor() as i32).clamp(0, 12) as usize; let s = format!("{x:.digits$}"); let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }; if s == "-0" { "0".into() } else { s.replace('-', "−") }
}
struct P<'a> { v: &'a [T], i: usize, deep: u32 }
impl P<'_> {
    fn next(&self) -> Option<T> { self.v.get(self.i).copied() }
    fn sum(&mut self) -> Option<f64> {
        let mut n = self.times()?.0;
        while let Some(T::Op(c @ ('+' | '-'))) = self.next() { self.i += 1; let (m, share) = self.times()?; let m = if share { n * m } else { m }; if c == '+' { n += m } else { n -= m } } Some(n)
    }
    /// The second one: a share alone, as in 200 + 15 %, which means 15 % of the 200.
    fn times(&mut self) -> Option<(f64, bool)> {
        let (mut n, mut share) = self.sign()?;
        while let Some(T::Op(c @ ('*' | '/'))) = self.next() { self.i += 1; let m = self.sign()?.0; if c == '*' { n *= m } else { n /= m } share = false; } Some((n, share))
    }
    fn sign(&mut self) -> Option<(f64, bool)> { match self.next()? { T::Op('-') => { self.down()?; let r = self.sign()?; self.deep -= 1; Some((-r.0, r.1)) } T::Op('+') => { self.down()?; let r = self.sign(); self.deep -= 1; r } _ => self.power() } }
    fn down(&mut self) -> Option<()> { self.i += 1; self.deep += 1; (self.deep < 60).then_some(()) }
    fn power(&mut self) -> Option<(f64, bool)> { let (n, share) = self.one()?; if self.next() == Some(T::Op('^')) { self.down()?; let m = self.sign()?.0; self.deep -= 1; return Some((n.powf(m), false)); } Some((n, share)) }
    fn one(&mut self) -> Option<(f64, bool)> {
        let n = match self.next()? { T::Num(n) => { self.i += 1; n } T::Open => { self.down()?; let n = self.sum()?; self.deep -= 1; if self.next() == Some(T::Shut) { self.i += 1; } else if self.i != self.v.len() { return None; } n } T::Root => { self.down()?; let n = self.one()?.0; self.deep -= 1; n.sqrt() } _ => return None };
        if self.next() == Some(T::Percent) { self.i += 1; return Some((n / 100.0, true)); } Some((n, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sums_come_out_right() {
        for (a, b) in [("2+2", "4"), ("2 + 3 * 4", "14"), ("(2+3)*4", "20"), ("(2+3)4", ""), ("2(3+4)", "14"), ("0.1+0.2", "0.3"), ("1/3", "0.333333333333"), ("10-12", "−2"), ("-3^2", "−9"), ("2^3^2", "512"), ("2^-1", "0.5"), ("200+15%", "230"), ("200-15%", "170"), ("200*15%", "30"), ("50%", ""), ("50%*8", "4"), ("√16+1", "5"), ("sqrt(2)^2", "2"), ("3x4", "12"), ("1920×1080", "2073600"), ("7÷2", "3.5"), ("12*(3+4", "84"), ("5+5=", "10"), ("1,000+5", "1005"), ("1,5+2", "3,5"), ("1.234,5+1", "1235,5"), ("1,234.5+1", "1235.5"), ("1.000.000/2", "500000"), ("0,125*8", "1"), ("1e5", ""), ("2**10", "1024"), ("99999999*99999999", "9.9999998 × 10^15"), ("1--1", "2"), (" 8 / 2 ", "4"), ("123456789012+0.5", "123456789012.5")] {
            assert_eq!(solve(a).map(|x| x.1).unwrap_or_default(), b, "{a}"); }
        assert_eq!(solve("1,000+5").unwrap().0, "1000 + 5"); assert_eq!(solve("-2*-3").unwrap().0, "−2 × −3");
    }
    #[test]
    fn what_is_no_sum_is_left_alone() { for a in ["", "7-zip", "2026", "c++", "3d", "+", "5+", "1/0", "x", "a+1", "192.168.1.1", "report 2-3", "1,,2+1", "..+1", "()", "2)", "-", "√", "√-1", "2026-12-", "1.2.3+1", "%", "5 5"] { assert_eq!(solve(a), None, "{a}"); } }
    #[test]
    fn nothing_typed_can_break_it() { let c: Vec<char> = "0123.,+-*/^()% x√=".chars().collect(); let mut x = 88172645463325252u64; for _ in 0..200_000 { let n = x % 14; let s: String = (0..n).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; c[(x % c.len() as u64) as usize] }).collect(); let _ = solve(&s); x = x.wrapping_add(1); } assert_eq!(solve(&("(".repeat(150) + "1+1")), None); assert_eq!(solve(&("-".repeat(150) + "1")), None); }
}

//! Những ngày ai cũng biết, theo lịch dương hay lịch âm: lần tới là ngày nào.
//! Điện thoại và máy tính dùng chung.
use crate::moon;
use crate::when::Text;

/// "tết", "noel", "rằm tháng này": tên nó, lần tới (day_number)
pub fn next(t: &Text, today: i64) -> Option<(String, i64)> {
    feast(t, today).map(|x| (x.0.to_string(), x.1)).or_else(|| moon_day(t, today))
}

/// the full moon, the first of a month of the moon: "rằm tháng này", "rằm tháng bảy"
fn moon_day(t: &Text, today: i64) -> Option<(String, i64)> {
    const MONTHS: [(&str, i64); 13] = [("giêng", 1), ("hai", 2), ("ba", 3), ("tư", 4), ("năm", 5), ("sáu", 6), ("bảy", 7), ("tám", 8), ("chín", 9), ("mười một", 11), ("mười hai", 12), ("mười", 10), ("chạp", 12)];
    let (name, day, n) = [("Rằm", 15, &["rằm"][..]), ("Mùng một", 1, &["mùng 1", "mồng 1", "mùng một", "mồng một"])].into_iter().find_map(|(name, day, w)| Some((name, day, t.has_any(w)?.1)))?;
    let of = |n: i64| { let d = moon::date_of(n); moon::lunar(d.0, d.1, d.2) };
    let month = if t.is(n, "tháng") { t.b.get(n + 1).and_then(|b| b.num).map(|m| m as i64).or_else(|| MONTHS.iter().find(|m| t.words(n + 1, m.0).is_some()).map(|m| m.1)) } else { None };
    if let Some(m) = month {
        let x = moon::solar(day, m, today)?;
        return Some((format!("{name} tháng {}", match m { 1 => "giêng".into(), 12 => "chạp".into(), m => m.to_string() }), moon::day_number(x.0, x.1, x.2)));
    }
    // ("tháng sau" is not this month's, even when that is still to come)
    let this = of(today).1;
    let next = t.words(n, "tháng sau").is_some();
    (today..today + 62).find(|n| { let l = of(*n); l.0 == day && !(next && l.1 == this) }).map(|n| (name.into(), n))
}
/// its name, when it is next (day_number)
fn feast(t: &Text, today: i64) -> Option<(&'static str, i64)> {
    // (a day of the moon's year, or of the sun's)
    const DAYS: [(&[&str], &str, i64, i64, bool); 12] = [
        (&["tết trung thu", "trung thu"], "Trung thu", 15, 8, true),
        (&["tết dương", "tết tây", "năm mới dương lịch"], "Tết dương", 1, 1, false),
        (&["tết đoan ngọ", "đoan ngọ"], "Đoan ngọ", 5, 5, true),
        (&["tết", "năm mới", "tết ta", "tết nguyên đán"], "Tết", 1, 1, true),
        (&["giỗ tổ"], "Giỗ tổ", 10, 3, true),
        (&["vu lan"], "Vu lan", 15, 7, true),
        (&["noel", "giáng sinh"], "Noel", 25, 12, false),
        (&["valentine"], "Valentine", 14, 2, false),
        (&["halloween"], "Halloween", 31, 10, false),
        (&["quốc khánh"], "Quốc khánh", 2, 9, false),
        (&["ông công ông táo", "ông táo"], "Ông Công ông Táo", 23, 12, true),
        (&["ngày nhà giáo"], "Ngày nhà giáo", 20, 11, false),
    ];
    let d = DAYS.iter().find(|d| t.has_any(d.0).is_some())?;
    let at = if d.4 {
        let x = moon::solar(d.2, d.3, today)?;
        moon::day_number(x.0, x.1, x.2)
    } else {
        (today..today + 367).find(|n| { let x = moon::date_of(*n); (x.0, x.1) == (d.2, d.3) })?
    };
    Some((d.1, at))
}

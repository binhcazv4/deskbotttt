//! Lịch âm Việt Nam (múi giờ 7), theo thuật toán của Hồ Ngọc Đức: tính từ vị trí mặt
//! trăng và mặt trời, đúng cho khoảng 1900–2199.
use std::f64::consts::PI;

const ZONE: f64 = 7.0;

/// số ngày Julius của một ngày dương
pub fn day_number(d: i64, m: i64, y: i64) -> i64 {
    let a = (14 - m) / 12;
    let (y, m) = (y + 4800 - a, m + 12 * a - 3);
    d + (153 * m + 2) / 5 + 365 * y + y / 4 - y / 100 + y / 400 - 32045
}
pub fn date_of(jd: i64) -> (i64, i64, i64) {
    let a = jd + 32044;
    let b = (4 * a + 3) / 146_097;
    let c = a - b * 146_097 / 4;
    let d = (4 * c + 3) / 1461;
    let e = c - 1461 * d / 4;
    let m = (5 * e + 2) / 153;
    (e - (153 * m + 2) / 5 + 1, m + 3 - 12 * (m / 10), b * 100 + d - 4800 + m / 10)
}

/// ngày có trăng mới thứ k kể từ 1/1/1900
fn new_moon(k: i64) -> i64 {
    let k = k as f64;
    let t = k / 1236.85;
    let (t2, t3, dr) = (t * t, t * t * t, PI / 180.0);
    let mean = 2_415_020.759_33 + 29.530_588_68 * k + 0.000_117_8 * t2 - 0.000_000_155 * t3 + 0.000_33 * ((166.56 + 132.87 * t - 0.009_173 * t2) * dr).sin();
    let m = 359.2242 + 29.105_356_08 * k - 0.000_033_3 * t2 - 0.000_003_47 * t3;
    let mp = 306.0253 + 385.816_918_06 * k + 0.010_730_6 * t2 + 0.000_012_36 * t3;
    let f = 21.2964 + 390.670_506_46 * k - 0.001_652_8 * t2 - 0.000_002_39 * t3;
    let s = |x: f64| (x * dr).sin();
    let c = (0.1734 - 0.000_393 * t) * s(m) + 0.0021 * s(2.0 * m) - 0.4068 * s(mp) + 0.0161 * s(2.0 * mp) - 0.0004 * s(3.0 * mp) + 0.0104 * s(2.0 * f) - 0.0051 * s(m + mp) - 0.0074 * s(m - mp) + 0.0004 * s(2.0 * f + m) - 0.0004 * s(2.0 * f - m) - 0.0006 * s(2.0 * f + mp) + 0.0010 * s(2.0 * f - mp) + 0.0005 * s(2.0 * mp + m);
    let dt = if t < -11.0 { 0.001 + 0.000_839 * t + 0.000_226_1 * t2 - 0.000_008_45 * t3 - 0.000_000_081 * t * t3 } else { -0.000_278 + 0.000_265 * t + 0.000_262 * t2 };
    (mean + c - dt + 0.5 + ZONE / 24.0).floor() as i64
}
/// mặt trời ở cung nào (0..11) lúc nửa đêm của ngày này
fn sun(jd: i64) -> i64 {
    let t = (jd as f64 - 2_451_545.5 - ZONE / 24.0) / 36525.0;
    let (t2, dr) = (t * t, PI / 180.0);
    let m = 357.5291 + 35_999.050_3 * t - 0.000_155_9 * t2 - 0.000_000_48 * t * t2;
    let l0 = 280.466_45 + 36_000.769_83 * t + 0.000_303_2 * t2;
    let dl = (1.9146 - 0.004_817 * t - 0.000_014 * t2) * (m * dr).sin() + (0.019_993 - 0.000_101 * t) * (2.0 * m * dr).sin() + 0.000_29 * (3.0 * m * dr).sin();
    let l = (l0 + dl) * dr;
    let l = l - 2.0 * PI * (l / (2.0 * PI)).floor();
    (l / PI * 6.0).floor() as i64
}
/// ngày đầu của tháng mười một âm trong năm
fn eleventh(y: i64) -> i64 {
    let off = day_number(31, 12, y) - 2_415_021;
    let k = (off as f64 / 29.530_588_853) as i64;
    let nm = new_moon(k);
    if sun(nm) >= 9 { new_moon(k - 1) } else { nm }
}
/// tháng nhuận nằm sau tháng mười một mấy tháng
fn leap(a11: i64) -> i64 {
    let k = ((a11 as f64 - 2_415_021.076_998_695) / 29.530_588_853 + 0.5) as i64;
    let (mut i, mut arc) = (1, sun(new_moon(k + 1)));
    loop {
        let last = arc;
        i += 1;
        arc = sun(new_moon(k + i));
        if arc == last || i >= 14 {
            return i - 1;
        }
    }
}

/// ngày, tháng, năm âm, có phải tháng nhuận
pub fn lunar(d: i64, m: i64, y: i64) -> (i64, i64, i64, bool) {
    let jd = day_number(d, m, y);
    let k = ((jd as f64 - 2_415_021.076_998_695) / 29.530_588_853) as i64;
    let mut start = new_moon(k + 1);
    if start > jd {
        start = new_moon(k);
    }
    let (a, b, year) = {
        let a = eleventh(y);
        if a >= start { (eleventh(y - 1), a, y) } else { (a, eleventh(y + 1), y + 1) }
    };
    let far = (start - a) / 29;
    let (mut month, mut is_leap) = (far + 11, false);
    if b - a > 365 {
        let l = leap(a);
        if far >= l {
            month = far + 10;
            is_leap = far == l;
        }
    }
    if month > 12 {
        month -= 12;
    }
    (jd - start + 1, month, if month >= 11 && far < 4 { year - 1 } else { year }, is_leap)
}

/// ngày dương của mùng một tết rơi vào năm này
#[cfg(test)]
pub fn tet(y: i64) -> (i64, i64, i64) {
    // (tết luôn nằm giữa 20/1 và 21/2)
    let from = day_number(20, 1, y);
    (0..34).map(|k| date_of(from + k)).find(|d| lunar(d.0, d.1, d.2).0 == 1 && lunar(d.0, d.1, d.2).1 == 1).unwrap_or((1, 2, y))
}

/// ngày dương gần nhất, từ `from` (day_number) trở đi, của một ngày âm (không tính tháng nhuận)
#[allow(dead_code)]
pub fn solar(day: i64, month: i64, from: i64) -> Option<(i64, i64, i64)> {
    (from..from + 800).map(date_of).find(|d| { let l = lunar(d.0, d.1, d.2); (l.0, l.1, l.3) == (day, month, false) })
}

const STEMS: [&str; 10] = ["Canh", "Tân", "Nhâm", "Quý", "Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ"];
const BRANCHES: [&str; 12] = ["Thân", "Dậu", "Tuất", "Hợi", "Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi"];
pub fn year_name(y: i64) -> String {
    format!("{} {}", STEMS[y.rem_euclid(10) as usize], BRANCHES[y.rem_euclid(12) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_days() {
        // những ngày tết ai cũng biết
        for (y, d) in [(2020, (25, 1)), (2021, (12, 2)), (2022, (1, 2)), (2023, (22, 1)), (2024, (10, 2)), (2025, (29, 1)), (2026, (17, 2)), (2027, (6, 2)), (2028, (26, 1)), (2030, (2, 2))] {
            let t = tet(y);
            assert_eq!((t.0, t.1), d, "{y}");
        }
        // trung thu, giỗ tổ, tháng nhuận
        assert_eq!(lunar(25, 9, 2026), (15, 8, 2026, false));
        assert_eq!(lunar(6, 10, 2025), (15, 8, 2025, false));
        assert_eq!(lunar(26, 4, 2026), (10, 3, 2026, false));
        assert_eq!(lunar(25, 7, 2025), (1, 6, 2025, true));
        assert_eq!(lunar(28, 12, 2026).2, 2026);
        assert_eq!(lunar(5, 2, 2027).1, 12);
        assert_eq!((year_name(2026).as_str(), year_name(2027).as_str(), year_name(2000).as_str()), ("Bính Ngọ", "Đinh Mùi", "Canh Thìn"));
        // từ ngày âm ra ngày dương: kể từ hôm đó
        assert_eq!(solar(1, 1, day_number(29, 12, 2026)), Some((6, 2, 2027)));
        assert_eq!(solar(15, 8, day_number(25, 9, 2026)), Some((25, 9, 2026)));
        assert_eq!(solar(15, 8, day_number(26, 9, 2026)), Some((15, 9, 2027)));
        assert_eq!(solar(31, 1, day_number(1, 1, 2027)), None);
        for d in [day_number(1, 1, 2000), day_number(29, 2, 2024), day_number(31, 12, 2199)] {
            let (a, b, c) = date_of(d);
            assert_eq!(day_number(a, b, c), d);
        }
    }
    #[test]
    fn every_day_follows_the_last() {
        let (from, to) = (day_number(1, 1, 2024), day_number(31, 12, 2032));
        let mut last = lunar(31, 12, 2023);
        for n in from..=to {
            let (d, m, y) = date_of(n);
            let l = lunar(d, m, y);
            assert!((l.0 == last.0 + 1 && (l.1, l.2, l.3) == (last.1, last.2, last.3)) || (l.0 == 1 && (29..=30).contains(&last.0)), "{d}/{m}/{y}: {last:?} → {l:?}");
            assert!((1..=12).contains(&l.1) && l.2 >= last.2);
            last = l;
        }
    }
}

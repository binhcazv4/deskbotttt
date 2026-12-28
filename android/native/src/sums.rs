//! Tính nhẩm: "15% của 230k", "1tr2 + 300k", "căn 2", "5 inch ra cm", "100 f sang c".
use crate::when::{bits, number, Bit};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Num(f64),
    /// + - * / ^
    Op(char),
    Open,
    Shut,
    Percent,
    Root,
}

fn scale(w: &str) -> Option<f64> {
    Some(match w {
        "k" | "nghìn" | "ngàn" | "nghin" | "ngan" => 1e3,
        "tr" | "triệu" | "trieu" | "củ" | "m" => 1e6,
        "tỷ" | "tỉ" | "ty" => 1e9,
        "trăm" | "tram" => 1e2,
        _ => return None,
    })
}

/// những mẩu của phép tính; có chữ lạ thì không phải phép tính
fn read(b: &[Bit]) -> Option<Vec<Part>> {
    let mut l: Vec<Part> = Vec::new();
    let mut k = 0;
    while k < b.len() {
        let x = &b[k];
        let next = |n: usize| b.get(k + n).map_or("", |b| b.text.as_str());
        if let Some(mut n) = x.num {
            k += 1;
            // "2 triệu", "1tr2" (một triệu hai), "2k5", "3 triệu rưỡi"
            while let Some(s) = b.get(k).and_then(|b| scale(&b.text).filter(|_| b.text != "m" || b.glued)) {
                n *= s;
                k += 1;
                if let Some(d) = b.get(k).filter(|b| b.glued && b.num.is_some() && b.text.len() <= 3 && b.text.bytes().all(|c| c.is_ascii_digit())) {
                    n += d.num? * s / 10f64.powi(d.text.len() as i32);
                    k += 1;
                } else if b.get(k).is_some_and(|b| ["rưỡi", "ruoi"].contains(&b.text.as_str())) {
                    n += s / 2.0;
                    k += 1;
                }
            }
            // (tiền thì là tiền)
            k += usize::from(b.get(k).is_some_and(|b| ["đ", "₫", "đồng", "vnd"].contains(&b.text.as_str())));
            l.push(Part::Num(n));
            continue;
        }
        let (p, n) = match x.text.as_str() {
            "+" | "cộng" | "cong" => (Part::Op('+'), 1),
            "-" | "−" | "–" | "trừ" | "tru" => (Part::Op('-'), 1),
            "*" if next(1) == "*" => (Part::Op('^'), 2),
            "*" | "×" | "x" | "·" | "nhân" | "nhan" => (Part::Op('*'), 1),
            "/" | ":" | "÷" | "chia" => (Part::Op('/'), 1),
            "^" | "mũ" => (Part::Op('^'), 1),
            "²" => {
                l.extend([Part::Op('^'), Part::Num(2.0)]);
                k += 1;
                continue;
            }
            "(" => (Part::Open, 1),
            ")" => (Part::Shut, 1),
            "%" => (Part::Percent, 1),
            "phần" if next(1) == "trăm" => (Part::Percent, 2),
            "phan" if next(1) == "tram" => (Part::Percent, 2),
            "của" | "cua" if l.last() == Some(&Part::Percent) => (Part::Op('*'), 1),
            "căn" | "sqrt" | "√" => (Part::Root, if ["bậc", "bac"].contains(&next(1)) { 3 } else { 1 }),
            "pi" | "π" => (Part::Num(std::f64::consts::PI), 1),
            _ => return None,
        };
        l.push(p);
        k += n;
    }
    Some(l)
}

struct Sum<'a> {
    l: &'a [Part],
    k: usize,
    deep: u8,
}
/// giá trị, và nó có đang là phần trăm
type Value = (f64, bool);
impl Sum<'_> {
    fn eat(&mut self, p: Part) -> bool {
        let yes = self.l.get(self.k) == Some(&p);
        self.k += usize::from(yes);
        yes
    }
    fn sum(&mut self) -> Option<f64> {
        let (v, p) = self.product()?;
        let mut a = if p { v / 100.0 } else { v };
        loop {
            let s = if self.eat(Part::Op('+')) { 1.0 } else if self.eat(Part::Op('-')) { -1.0 } else { return Some(a) };
            // "230k - 15%": bớt đi mười lăm phần trăm của nó
            let (b, p) = self.product()?;
            a += s * if p { a * b / 100.0 } else { b };
        }
    }
    fn product(&mut self) -> Option<Value> {
        let mut a = self.power()?;
        loop {
            let div = if self.eat(Part::Op('*')) { false } else if self.eat(Part::Op('/')) { true } else { return Some(a) };
            let b = self.power()?;
            let whole = |v: Value| if v.1 { v.0 / 100.0 } else { v.0 };
            a = (if div { whole(a) / whole(b) } else { whole(a) * whole(b) }, false);
        }
    }
    fn power(&mut self) -> Option<Value> {
        if self.eat(Part::Op('-')) {
            let v = self.power()?;
            return Some((-v.0, v.1));
        }
        let a = self.one()?;
        if self.eat(Part::Op('^')) {
            let b = self.power()?;
            return Some((a.0.powf(b.0), false));
        }
        Some(if self.eat(Part::Percent) { (a.0, true) } else { a })
    }
    fn one(&mut self) -> Option<Value> {
        self.deep += 1;
        if self.deep > 60 {
            return None;
        }
        let v = match *self.l.get(self.k)? {
            Part::Num(n) => {
                self.k += 1;
                n
            }
            Part::Root => {
                self.k += 1;
                self.one()?.0.sqrt()
            }
            Part::Open => {
                self.k += 1;
                let v = self.sum()?;
                // (đang gõ dở thì chưa có dấu đóng)
                self.eat(Part::Shut);
                v
            }
            _ => return None,
        };
        self.deep -= 1;
        Some((v, false))
    }
}

/// tên, thuộc loại nào, bằng bao nhiêu đơn vị gốc
const UNITS: [(&str, u8, f64, &str); 44] = [
    ("mm", 0, 0.001, "mm"), ("cm", 0, 0.01, "cm"), ("dm", 0, 0.1, "dm"), ("m", 0, 1.0, "m"), ("mét", 0, 1.0, "m"), ("km", 0, 1000.0, "km"), ("cây", 0, 1000.0, "km"), ("inch", 0, 0.0254, "inch"), ("in", 0, 0.0254, "inch"), ("ft", 0, 0.3048, "ft"), ("feet", 0, 0.3048, "ft"), ("foot", 0, 0.3048, "ft"), ("yard", 0, 0.9144, "yard"), ("dặm", 0, 1609.344, "dặm"), ("mile", 0, 1609.344, "dặm"), ("miles", 0, 1609.344, "dặm"), //
    ("mg", 1, 0.001, "mg"), ("g", 1, 1.0, "g"), ("gram", 1, 1.0, "g"), ("lạng", 1, 100.0, "lạng"), ("kg", 1, 1000.0, "kg"), ("ký", 1, 1000.0, "kg"), ("cân", 1, 1000.0, "kg"), ("yến", 1, 10_000.0, "yến"), ("tạ", 1, 100_000.0, "tạ"), ("tấn", 1, 1e6, "tấn"), ("lb", 1, 453.592_37, "lb"), ("pound", 1, 453.592_37, "lb"), ("oz", 1, 28.349_523, "oz"), //
    ("ml", 2, 1.0, "ml"), ("lít", 2, 1000.0, "lít"), ("l", 2, 1000.0, "lít"), ("gallon", 2, 3785.411_784, "gallon"), //
    ("byte", 3, 1.0, "byte"), ("kb", 3, 1024.0, "KB"), ("mb", 3, 1_048_576.0, "MB"), ("gb", 3, 1_073_741_824.0, "GB"), ("tb", 3, 1_099_511_627_776.0, "TB"), //
    ("c", 4, 0.0, "°C"), ("f", 4, 1.0, "°F"), //
    ("kmh", 5, 1.0, "km/h"), ("mph", 5, 1.609_344, "mph"), ("mps", 5, 3.6, "m/s"), ("knot", 5, 1.852, "knot"),
];

/// "5 inch ra cm"
fn turns(b: &[Bit]) -> Option<(f64, &'static str)> {
    let n = b.first()?.num?;
    let unit = |k: usize| UNITS.iter().find(|u| b.get(k).is_some_and(|b| b.text == u.0));
    let from = unit(1)?;
    let to = b.get(2).filter(|b| ["ra", "sang", "to", "=", "thành", "bằng", "thanh"].contains(&b.text.as_str()))?;
    let skip = if to.text == "bằng" || to.text == "=" { (3..6).find(|k| unit(*k).is_some())? } else { 3 };
    let to = unit(skip)?;
    if to.1 != from.1 || b.len() > skip + 1 {
        return None;
    }
    Some((
        match (from.1, from.2 as u8, to.2 as u8) {
            (4, 0, 1) => n * 1.8 + 32.0,
            (4, 1, 0) => (n - 32.0) / 1.8,
            (4, ..) => n,
            _ => n * from.2 / to.2,
        },
        to.3,
    ))
}

/// 1234567.891 → "1.234.567,891"
pub fn show(v: f64) -> String {
    let digits = if v.abs() >= 1000.0 { 2 } else if v.abs() >= 1.0 { 4 } else { 8 };
    let s = format!("{:.*}", digits, v.abs());
    let (a, b) = s.split_once('.').unwrap_or((&s, ""));
    let b = b.trim_end_matches('0');
    let mut whole = String::new();
    for (k, c) in a.chars().enumerate() {
        if k > 0 && (a.len() - k) % 3 == 0 {
            whole.push('.');
        }
        whole.push(c);
    }
    let zero = whole == "0" && b.is_empty();
    format!("{}{whole}{}{b}", if v < 0.0 && !zero { "-" } else { "" }, if b.is_empty() { "" } else { "," })
}

/// Kết quả để đọc, và để chép. `None`: đây không phải phép tính
pub fn work(s: &str) -> Option<(String, String)> {
    let mut b = bits(s);
    let drop = |b: &mut Vec<Bit>, l: &[&str], end: bool| {
        while let Some(x) = if end { b.last() } else { b.first() }.filter(|x| l.contains(&x.text.as_str())) {
            let _ = x;
            b.remove(if end { b.len() - 1 } else { 0 });
        }
    };
    drop(&mut b, &["tính", "tinh", "giúp", "t", "cho", "hộ", "xem", "coi", "="], false);
    drop(&mut b, &["=", "?", "bằng", "mấy", "bao", "nhiêu", "là", "thế", "vậy", "nhỉ", "bang", "may", "nhieu", "la"], true);
    // (số viết kiểu khác nhau: đọc lại cho chắc)
    b.iter_mut().filter(|x| x.num.is_none()).for_each(|x| x.num = number(&x.text).filter(|_| x.text.starts_with(|c: char| c.is_ascii_digit())));
    if let Some((v, u)) = turns(&b) {
        return Some((format!("{} {u}", show(v)), plain(v)));
    }
    let l = read(&b)?;
    // một con số trống thì chưa phải phép tính; "28/12", "7:30" là ngày giờ
    let ops = l.iter().filter(|p| matches!(p, Part::Op(_) | Part::Percent | Part::Root)).count();
    if ops == 0 || l.iter().filter(|p| matches!(p, Part::Num(_))).count() == 0 || (ops == 1 && b.len() == 3 && [":", "/"].contains(&b[1].text.as_str()) && b[1].glued && b[2].glued) {
        return None;
    }
    let mut p = Sum { l: &l, k: 0, deep: 0 };
    let v = p.sum()?;
    if p.k < l.len() || !v.is_finite() {
        return None;
    }
    Some((show(v), plain(v)))
}
fn plain(v: f64) -> String {
    let s = format!("{v:.8}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums() {
        for (s, r) in [
            ("1+1", "2"), ("12*35+7", "427"), ("tính 12 x 35 cộng 7", "427"), ("(1+2)*3^2", "27"), ("15% của 230k", "34.500"), ("230k - 15%", "195.500"), ("1tr2 + 300k", "1.500.000"), ("2k5*4", "10.000"), ("2 triệu rưỡi / 5", "500.000"), //
            ("100 chia 7", "14,2857"), ("căn bậc hai 2", "1,4142"), ("căn 144 = mấy", "12"), ("-5 + 3", "-2"), ("2^10", "1.024"), ("1.500.000đ / 3 là bao nhiêu", "500.000"), ("0,1+0,2", "0,3"), ("10 - 10", "0"), ("7 tỷ * 2", "14.000.000.000"), ("50%", "0,5"), ("1 / 8", "0,125"),
            ("5 inch ra cm", "12,7 cm"), ("70 kg sang lb", "154,3236 lb"), ("100 f sang c", "37,7778 °C"), ("3 gb ra mb", "3.072 MB"), ("10 km bằng bao nhiêu dặm", "6,2137 dặm"),
        ] {
            assert_eq!(work(s).map(|r| r.0).as_deref(), Some(r), "{s}");
        }
        for s in ["", "7", "28/12", "7:30", "mở brave", "1 + ", "nhắc t 10 phút", "x", "1/0", "5 inch ra kg", "a+b", "((((", "3 con mèo"] {
            assert!(work(s).is_none(), "{s}: {:?}", work(s));
        }
        assert_eq!(work("1tr2 + 300k").unwrap().1, "1500000");
        assert!(work(&"(".repeat(500)).is_none() && work(&format!("{}1+1", "(".repeat(40))).is_some());
    }
}

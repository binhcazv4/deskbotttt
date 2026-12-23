//! The resting island as pictures drawn ahead of time.
//!
//! A blink and each small expression are flip books of the engine's own
//! frames. The GPU draws all of them once, into one sheet; from then on the
//! screen's compositor only shows another part of the sheet at another place.
//! While the island rests there is no GPU context and nothing is drawn.
use crate::island::{Island, Place};
use crate::morph_engine::{emotion, Layer, Piece};

/// small expressions while nothing is asked: those that read well at this size
pub const IDLE: [&str; 9] = ["winking", "happy", "loving", "starstruck", "relaxed", "bored", "suspicious", "laughing", "cat"];
/// reactions that must be there without the GPU too
const REACT: [&str; 3] = ["sleepy", "electric", "dizzy"];
/// frames (60 Hz) of a blink, of a change of expression, of a look
pub const BLINK: usize = 12;
pub const CHANGE: usize = 12;
const SHEET_W: i32 = 512;

/// a part of the sheet, and where it goes on the screen (pixels)
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Cell {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub to: (i32, i32),
}

pub type Eyes = [Cell; 2];

#[derive(Default)]
pub struct Book {
    /// the sheet's size, and what to draw in each part of it (pixels). The
    /// eyes' parts have a black ground: they are opaque
    pub w: i32,
    pub h: i32,
    pub ink: Vec<(Cell, Vec<Layer>)>,
    pub body: Cell,
    pub rest: Eyes,
    pub blink: Vec<Eyes>,
    /// expression, its frames from the plain eyes to it
    pub change: Vec<(i32, Vec<Eyes>)>,
}

fn up(v: f32, to: i32) -> i32 {
    (v.ceil() as i32 + to - 1) / to * to
}

struct Pen {
    cw: i32,
    ch: i32,
    next: (i32, i32),
    ink: Vec<(Cell, Vec<Layer>)>,
}

impl Pen {
    /// one eye's pieces (on the screen, dp) to a free cell; `at`: the cell's
    /// place on the screen
    fn cell(&mut self, p: &[Piece], s: f32, at: (i32, i32), seen: (i32, i32)) -> Cell {
        if self.next.0 + self.cw > SHEET_W {
            self.next = (0, self.next.1 + self.ch);
        }
        let (x, y) = self.next;
        self.next.0 += self.cw;
        let c = Cell { x, y, w: self.cw, h: self.ch, to: seen };
        let (dx, dy) = ((x - at.0) as f32, (y - at.1) as f32);
        // the ground, a hair larger: its soft edge falls outside of the cell
        let half = (self.cw as f32 / 2.0, self.ch as f32 / 2.0);
        let ground = Piece { c: (x as f32 + half.0, y as f32 + half.1), b: (half.0 + 1.0, half.1 + 1.0), ..Default::default() };
        self.ink.push((c, vec![
            Layer { col: [0.0, 0.0, 0.0, 1.0], p: vec![ground] },
            Layer { col: [1.0; 4], p: p.iter().map(|q| scaled(q, s, dx, dy)).collect() },
        ]));
        c
    }
}

/// a piece in dp to pixels, moved
fn scaled(q: &Piece, s: f32, dx: f32, dy: f32) -> Piece {
    let mut p = *q;
    p.c = (q.c.0 * s + dx, q.c.1 * s + dy);
    p.b = (q.b.0 * s, q.b.1 * s);
    p.r = q.r * s;
    p.g = (q.g.0 * s, q.g.1 * s);
    p.k = q.k * s;
    p.wave = q.wave * s;
    p
}

fn settle(i: &mut Island) {
    for _ in 0..1200 {
        if !i.step(1.0 / 60.0) {
            break;
        }
    }
}

impl Book {
    pub fn new(place: Place) -> Book {
        let s = place.px;
        let mut i = Island::new(place);
        settle(&mut i);
        let still = i.eyes();
        let body = i.body();
        let (ew, eh) = (still[0][0].b.0 * 2.0 * s, still[0][0].b.1 * 2.0 * s);
        let (cw, ch) = (up(ew * 1.35 + 4.0, 16), up(eh * 1.2 + 6.0, 16));
        // the cells' places: whole pixels, the eye in the middle
        let at = [0, 1].map(|n| {
            let c: (f32, f32) = still[n][0].c;
            ((c.0 * s - cw as f32 / 2.0).floor() as i32, (c.1 * s - ch as f32 / 2.0).floor() as i32)
        });
        // the body, on top of the sheet
        let (bw, bh) = (up(body.b.0 * 2.0 * s + 4.0, 16), up(body.b.1 * 2.0 * s + 4.0, 16));
        let to = ((body.c.0 * s - bw as f32 / 2.0).floor() as i32, (body.c.1 * s - bh as f32 / 2.0).floor() as i32);
        let mut pen = Pen { cw, ch, next: (0, bh), ink: Vec::new() };
        let mut b = Book { w: SHEET_W, body: Cell { x: 0, y: 0, w: bw, h: bh, to }, ..Default::default() };
        pen.ink.push((b.body, vec![Layer { col: [0.0, 0.0, 0.0, 1.0], p: vec![scaled(&body, s, -to.0 as f32, -to.1 as f32)] }]));

        // one picture for both eyes when they are the same (moved over)
        let mut both = |eyes: [Vec<Piece>; 2], same: bool| -> Eyes {
            let l = pen.cell(&eyes[0], s, at[0], at[0]);
            if same {
                [l, Cell { to: at[1], ..l }]
            } else {
                [l, pen.cell(&eyes[1], s, at[1], at[1])]
            }
        };
        let level = {
            let (l, r) = (still[0][0].c, still[1][0].c);
            let f = |v: f32| (v * s).fract();
            (f(l.0) - f(r.0)).abs() < 0.02 && (l.1 - r.1).abs() < 0.01
        };
        b.rest = both(still.clone(), level);
        i.blink();
        for _ in 0..BLINK {
            i.step(1.0 / 60.0);
            b.blink.push(both(i.eyes(), level));
        }
        settle(&mut i);
        for n in IDLE.iter().chain(&REACT) {
            let e = emotion(n);
            i.expr = e;
            // is it the same in both eyes?
            let mut end = Island::new(place);
            end.expr = e;
            settle(&mut end);
            let k = end.eyes();
            let gap = still[1][0].c.0 - still[0][0].c.0;
            let same = level && {
                let (l, r) = (&k[0][0], &k[1][0]);
                (l.c.0 + gap - r.c.0).abs() < 0.05 && (l.c.1 - r.c.1).abs() < 0.05 && (l.b.0 - r.b.0).abs() < 0.05 && (l.b.1 - r.b.1).abs() < 0.05 && (l.rot - r.rot).abs() < 0.01 && l.s == r.s
            };
            let mut f = Vec::with_capacity(CHANGE);
            for n in 1..=CHANGE {
                // the engine's 0.36 s in 0.2: these eyes are small
                i.step(0.38 / CHANGE as f32);
                f.push(both(if n == CHANGE { k.clone() } else { i.eyes() }, same));
            }
            b.change.push((e, f));
            i.expr = 0;
            settle(&mut i);
        }
        b.h = pen.next.1 + ch;
        b.ink = pen.ink;
        b
    }

    pub fn change(&self, e: i32) -> Option<&Vec<Eyes>> {
        self.change.iter().find(|c| c.0 == e).map(|c| &c.1)
    }
}

/// Where a look is, `t` of the way (0..1): off gently, there gently
pub fn glide(a: (i32, i32), b: (i32, i32), t: f32) -> (i32, i32) {
    let t = t.clamp(0.0, 1.0);
    let k = t * t * t * (10.0 - 15.0 * t + 6.0 * t * t);
    let f = |a: i32, b: i32| a + ((b - a) as f32 * k).round() as i32;
    (f(a.0, b.0), f(a.1, b.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_frame_is_inside_its_cell() {
        for (s, size) in [(3.0, 1.0), (3.533, 1.0), (3.0, 1.3), (3.0, 0.85)] {
            let b = Book::new(Place { size, px: s, ..Default::default() });
            assert!(b.h * b.w * 4 < 7 << 20, "the sheet is {} x {}", b.w, b.h);
            for (c, l) in &b.ink[1..] {
                let (mx, my) = (c.x as f32 + c.w as f32 / 2.0, c.y as f32 + c.h as f32 / 2.0);
                for q in &l[1].p {
                    let m = if q.s[0].1 + q.s[1].1 > 0.0 { 1.0 } else { 0.0 };
                    let (hw, hh) = (q.b.0.max(q.g.0 * m), q.b.1.max(q.g.1 * m));
                    let (sn, cs) = (q.rot.sin().abs(), q.rot.cos().abs());
                    let (hw, hh) = (hw * cs + hh * sn, hw * sn + hh * cs);
                    assert!((q.c.0 - mx).abs() + hw <= c.w as f32 / 2.0 - 0.4, "scale {s}, size {size}: too wide, {hw}");
                    assert!((q.c.1 - my).abs() + hh <= c.h as f32 / 2.0 - 0.4, "scale {s}, size {size}: too tall, {hh}");
                }
            }
            println!("scale {s}, size {size}: {} x {}, {} KB, {} pictures", b.w, b.h, b.w * b.h * 4 / 1024, b.ink.len());
        }
    }

    #[test]
    fn a_look_arrives() {
        assert_eq!(glide((0, 0), (9, -4), 0.0), (0, 0));
        assert_eq!(glide((0, 0), (9, -4), 1.0), (9, -4));
        assert_eq!(glide((9, -4), (-9, 3), 2.0), (-9, 3));
    }
}

//! The resting eyes as pictures drawn ahead of time.
//!
//! A blink and some small feelings are flip books of the engine's own frames.
//! The GPU draws all of them once, into one sheet; from then on the screen's
//! compositor only shows another part of the sheet at another place. While
//! DeskBot rests there is no GPU context and nothing is drawn.
use crate::feel::{self, FEELS};
use crate::island::{Island, Place, Shape};
use crate::luck::Day;
use crate::morph_engine::{Layer, Piece};

/// frames (60 Hz) of a blink, of a change of feeling
pub const BLINK: usize = 12;
pub const CHANGE: usize = 10;
/// feelings in one book (it is made anew now and then, with others)
pub const PICKS: usize = 6;
const SHEET_W: i32 = 480;

/// a part of the sheet, and where it goes, from the middle of the face (pixels)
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
    /// the sheet's size, and what to draw in each part of it (pixels)
    pub w: i32,
    pub h: i32,
    pub ink: Vec<(Cell, Vec<Layer>)>,
    pub rest: Eyes,
    pub blink: Vec<Eyes>,
    /// feeling, its frames from the plain eyes to it
    pub change: Vec<(usize, Vec<Eyes>)>,
}

/// Feelings for the next while: any of those that read well this small and
/// live from moving (the pictures can be moved, nothing else)
pub fn picks(mut seed: u32) -> Vec<usize> {
    let mut all: Vec<usize> = (0..FEELS.len()).filter(|n| FEELS[*n].small && FEELS[*n].go.only_moves()).collect();
    for n in (1..all.len()).rev() {
        seed = (seed | 1).wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        all.swap(n, (seed >> 8) as usize % (n + 1));
    }
    all.truncate(PICKS);
    all
}

fn up(v: f32, to: i32) -> i32 {
    (v.ceil() as i32 + to - 1) / to * to
}

struct Pen {
    cw: i32,
    ch: i32,
    next: (i32, i32),
    mid: (i32, i32),
    ink: Vec<(Cell, Vec<Layer>)>,
}

impl Pen {
    /// one eye (on the screen, dp) to a free cell; `at`: the cell's place on the screen
    fn cell(&mut self, eye: &[Layer], s: f32, at: (i32, i32)) -> Cell {
        if self.next.0 + self.cw > SHEET_W {
            self.next = (0, self.next.1 + self.ch);
        }
        let (x, y) = self.next;
        self.next.0 += self.cw;
        let c = Cell { x, y, w: self.cw, h: self.ch, to: at };
        let (dx, dy) = ((x - at.0 - self.mid.0) as f32, (y - at.1 - self.mid.1) as f32);
        self.ink.push((c, eye.iter().map(|l| Layer { col: l.col, p: l.p.iter().map(|q| scaled(q, s, dx, dy)).collect() }).collect()));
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

/// is the right eye the left one, moved over?
fn same(l: &[Layer], r: &[Layer], over: f32) -> bool {
    l.len() == r.len()
        && l.iter().zip(r).all(|(l, r)| {
            l.p.len() == r.p.len()
                && l.p.iter().zip(&r.p).all(|(a, b)| {
                    let n = |a: f32, b: f32| (a - b).abs() < 0.03;
                    n(a.c.0 + over, b.c.0) && n(a.c.1, b.c.1) && n(a.b.0, b.b.0) && n(a.b.1, b.b.1) && n(a.rot, b.rot) && a.s == b.s && n(a.wave, b.wave)
                })
        })
}

impl Book {
    pub fn new(place: Place, picks: &[usize], day: Day) -> Book {
        let s = place.px;
        let mut i = Island::new(place);
        i.moves = false;
        settle(&mut i);
        let still = i.eyes();
        let (ew, eh) = (still[0][0].p[0].b.0 * 2.0 * s, still[0][0].p[0].b.1 * 2.0 * s);
        let (cw, ch) = (up(ew * 1.6 + 4.0, 8), up(eh * 1.4 + 4.0, 8));
        // (as large as the plain eyes need it, whatever today's are)
        i.dress(day);
        settle(&mut i);
        let still = i.eyes();
        // the cells' places: whole pixels, the eye in the middle
        let mid = home(&place);
        let at = [0, 1].map(|n| {
            let c = still[n][0].p[0].c;
            let whole = |v: f32| (v + 0.02).floor() as i32;
            (whole(c.0 * s - cw as f32 / 2.0) - mid.0, whole(c.1 * s - ch as f32 / 2.0) - mid.1)
        });
        let mut pen = Pen { cw, ch, next: (0, 0), mid, ink: Vec::new() };
        let mut b = Book { w: SHEET_W, ..Default::default() };

        // one picture for both eyes when they are the same (moved over)
        let over = still[1][0].p[0].c.0 - still[0][0].p[0].c.0;
        let whole = (over * s - (over * s).round()).abs() < 0.05;
        let mut both = |eyes: [Vec<Layer>; 2]| -> Eyes {
            let l = pen.cell(&eyes[0], s, at[0]);
            if whole && same(&eyes[0], &eyes[1], over) {
                [l, Cell { to: at[1], ..l }]
            } else {
                [l, pen.cell(&eyes[1], s, at[1])]
            }
        };
        b.rest = both(still);
        i.blink();
        for _ in 0..BLINK {
            i.step(1.0 / 60.0);
            b.blink.push(both(i.eyes()));
        }
        settle(&mut i);
        for &n in picks {
            i.feel = n;
            let mut f = Vec::with_capacity(CHANGE);
            for k in 1..=CHANGE {
                if k == CHANGE {
                    settle(&mut i);
                } else {
                    // the engine's 0.36 s in 0.2: these eyes are small
                    i.step(0.38 / CHANGE as f32);
                }
                f.push(both(i.eyes()));
            }
            b.change.push((n, f));
            i.feel = 0;
            settle(&mut i);
        }
        b.h = pen.next.1 + ch;
        b.ink = pen.ink;
        b
    }

    pub fn change(&self, feel: usize) -> Option<&Vec<Eyes>> {
        self.change.iter().find(|c| c.0 == feel).map(|c| &c.1)
    }
}

/// The middle of the resting face on the screen (pixels)
pub fn home(p: &Place) -> (i32, i32) {
    let r = Shape::rest(p);
    (((r.x + r.fx) * p.px).round() as i32, ((r.y + r.fy) * p.px).round() as i32)
}
/// the resting head: left, top, right, bottom, corner (pixels). It is not on
/// the sheet: the window that is touched shows it
pub fn head(p: &Place) -> [f32; 5] {
    let r = Shape::rest(p);
    [r.x - r.w / 2.0, r.y - r.h / 2.0, r.x + r.w / 2.0, r.y + r.h / 2.0, r.r].map(|v| v * p.px)
}

/// Where a look is, `t` of the way (0..1): off gently, there gently
pub fn glide(a: (i32, i32), b: (i32, i32), t: f32) -> (i32, i32) {
    let t = t.clamp(0.0, 1.0);
    let k = t * t * t * (10.0 - 15.0 * t + 6.0 * t * t);
    let f = |a: i32, b: i32| a + ((b - a) as f32 * k).round() as i32;
    (f(a.0, b.0), f(a.1, b.1))
}

/// Where a feeling's movement has each eye `t` seconds after it is there:
/// pixels from its place
pub fn sway(feel: usize, t: f32, place: &Place) -> [(i32, i32); 2] {
    let f = &FEELS[feel];
    let p = f.go.pose(t, f.amp);
    // (in softly, whatever it begins with)
    let k = feel::smooth(t / 0.24) * place.px;
    let r = Shape::rest(place);
    let turn = |x: f32, y: f32, a: f32| {
        let (s, c) = a.to_radians().sin_cos();
        (x * c - y * s, x * s + y * c)
    };
    [0, 1].map(|n| {
        let x = if n == 0 { -r.ax } else { r.ax };
        let (a, b) = (turn(x, 0.0, f.look.tilt), turn(x + p.d[n].0 * r.eye, p.d[n].1 * r.eye, f.look.tilt + p.tilt));
        let far = |v: f32, most: f32| ((v.clamp(-most, most)) * k).round() as i32;
        (far(b.0 - a.0, 3.4 * place.size), far(b.1 - a.1, 5.0 * place.size))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_frame_is_inside_its_cell() {
        let all: Vec<usize> = (0..FEELS.len()).filter(|n| FEELS[*n].small).collect();
        for (s, size) in [(3.0, 1.0), (3.533, 1.0), (3.0, 1.3), (3.0, 0.85)] {
            let place = Place { size, px: s, ..Default::default() };
            let b = Book::new(place, &all, crate::luck::DAYS[(s * 7.0 + size * 10.0) as usize % 12]);
            for (c, l) in &b.ink {
                let (mx, my) = (c.x as f32 + c.w as f32 / 2.0, c.y as f32 + c.h as f32 / 2.0);
                for q in &l[0].p {
                    let m = (q.s[0].1 + q.s[1].1).min(1.0);
                    let (hw, hh) = (q.b.0 * (1.0 - m) + q.g.0 * m, q.b.1 * (1.0 - m) + q.g.1 * m);
                    let (sn, cs) = (q.rot.sin().abs(), q.rot.cos().abs());
                    let (hw, hh) = (hw * cs + hh * sn, hw * sn + hh * cs);
                    assert!((q.c.0 - mx).abs() + hw <= c.w as f32 / 2.0 - 0.4, "scale {s}, size {size}: too wide, {hw} at {}", q.c.0 - mx);
                    assert!((q.c.1 - my).abs() + hh <= c.h as f32 / 2.0 - 0.4, "scale {s}, size {size}: too tall, {hh} at {}", q.c.1 - my);
                }
            }
            // the same pictures wherever it lives
            let there = Book::new(Place { right: false, y: 200.0, ..place }, &picks(7), crate::luck::DAYS[7]);
            let one = Book::new(place, &picks(7), crate::luck::DAYS[7]);
            for (a, b) in one.ink.iter().zip(&there.ink) {
                assert!(a.0 == b.0 && (a.1[0].p[0].c.0 - b.1[0].p[0].c.0).abs() < 0.02 && (a.1[0].p[0].c.1 - b.1[0].p[0].c.1).abs() < 0.02, "scale {s}, size {size}: other pictures on the other side");
            }
            println!("scale {s}, size {size}: {} x {}, {} KB, {} pictures", one.w, one.h, one.w * one.h * 4 / 1024, one.ink.len());
            assert!(one.h * one.w * 4 < 3 << 20, "the sheet is {} x {}", one.w, one.h);
        }
    }

    #[test]
    fn a_new_choice_each_time() {
        let (a, b) = (picks(1), picks(2));
        assert!(a.len() == PICKS && b.len() == PICKS && a != b);
        let mut seen = std::collections::HashSet::new();
        for n in 0..200 {
            seen.extend(picks(n * 7919));
        }
        let small = FEELS.iter().filter(|f| f.small && f.go.only_moves()).count();
        assert!(seen.len() == small && small >= 30, "{} of {small}", seen.len());
    }

    #[test]
    fn a_look_arrives() {
        assert_eq!(glide((0, 0), (9, -4), 0.0), (0, 0));
        assert_eq!(glide((0, 0), (9, -4), 1.0), (9, -4));
        assert_eq!(glide((9, -4), (-9, 3), 2.0), (-9, 3));
    }

    /// the pictures move without a jump
    #[test]
    fn swaying_is_smooth() {
        let p = Place::default();
        for n in (0..FEELS.len()).filter(|n| FEELS[*n].small && FEELS[*n].go.only_moves()) {
            let mut was = [(0, 0); 2];
            for k in 0..240 {
                let now = sway(n, k as f32 / 60.0, &p);
                for (a, b) in was.iter().zip(now) {
                    assert!((a.0 - b.0).abs() <= 6 && (a.1 - b.1).abs() <= 6, "{} jumps from {a:?} to {b:?}", FEELS[n].name);
                }
                was = now;
            }
        }
    }
}

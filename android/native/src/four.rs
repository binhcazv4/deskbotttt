//! Four numbers at once. Spelled out, because what is built small does not find it
//! by itself; this is where nearly all of the time of the simulation goes.
#[derive(Clone, Copy)]
pub struct Four(four::T);
#[cfg(target_arch = "aarch64")]
mod four {
    pub use std::arch::aarch64::*;
    pub type T = float32x4_t;
    macro_rules! two {
        ($($name:ident $f:ident),*) => { $(#[inline(always)] pub fn $name(a: T, b: T) -> T { unsafe { $f(a, b) } })* };
    }
    two!(add vaddq_f32, sub vsubq_f32, mul vmulq_f32, div vdivq_f32, max vmaxq_f32, min vminq_f32);
    #[inline(always)]
    pub fn all(v: f32) -> T {
        unsafe { vdupq_n_f32(v) }
    }
    #[inline(always)]
    pub fn root(a: T) -> T {
        unsafe { vsqrtq_f32(a) }
    }
    #[inline(always)]
    pub fn get(a: &[f32; 4]) -> T {
        unsafe { vld1q_f32(a.as_ptr()) }
    }
    #[inline(always)]
    pub fn put(a: T, to: &mut [f32; 4]) {
        unsafe { vst1q_f32(to.as_mut_ptr(), a) }
    }
    #[inline(always)]
    pub fn bytes(a: T) -> [u8; 4] {
        unsafe {
            let n = vqmovn_u32(vcvtq_u32_f32(a));
            vget_lane_u32::<0>(vreinterpret_u32_u8(vqmovn_u16(vcombine_u16(n, n)))).to_le_bytes()
        }
    }
}
#[cfg(target_arch = "x86_64")]
mod four {
    pub use std::arch::x86_64::*;
    pub type T = __m128;
    macro_rules! two {
        ($($name:ident $f:ident),*) => { $(#[inline(always)] pub fn $name(a: T, b: T) -> T { unsafe { $f(a, b) } })* };
    }
    two!(add _mm_add_ps, sub _mm_sub_ps, mul _mm_mul_ps, div _mm_div_ps, max _mm_max_ps, min _mm_min_ps);
    #[inline(always)]
    pub fn all(v: f32) -> T {
        unsafe { _mm_set1_ps(v) }
    }
    #[inline(always)]
    pub fn root(a: T) -> T {
        unsafe { _mm_sqrt_ps(a) }
    }
    #[inline(always)]
    pub fn get(a: &[f32; 4]) -> T {
        unsafe { _mm_loadu_ps(a.as_ptr()) }
    }
    #[inline(always)]
    pub fn put(a: T, to: &mut [f32; 4]) {
        unsafe { _mm_storeu_ps(to.as_mut_ptr(), a) }
    }
    #[inline(always)]
    pub fn bytes(a: T) -> [u8; 4] {
        unsafe {
            let n = _mm_cvttps_epi32(a);
            let n = _mm_packs_epi32(n, n);
            _mm_cvtsi128_si32(_mm_packus_epi16(n, n)).to_le_bytes()
        }
    }
}
#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod four {
    pub type T = [f32; 4];
    macro_rules! two {
        ($($name:ident $f:expr),*) => { $(#[inline(always)] pub fn $name(a: T, b: T) -> T { let f: fn(f32, f32) -> f32 = $f; [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2]), f(a[3], b[3])] })* };
    }
    two!(add |a, b| a + b, sub |a, b| a - b, mul |a, b| a * b, div |a, b| a / b, max f32::max, min f32::min);
    pub fn all(v: f32) -> T {
        [v; 4]
    }
    pub fn root(a: T) -> T {
        a.map(f32::sqrt)
    }
    pub fn get(a: &[f32; 4]) -> T {
        *a
    }
    pub fn put(a: T, to: &mut [f32; 4]) {
        *to = a;
    }
    pub fn bytes(a: T) -> [u8; 4] {
        a.map(|v| v as u8)
    }
}
macro_rules! sums {
    ($($op:ident $f:ident),*) => { $(impl std::ops::$op for Four {
        type Output = Four;
        #[inline(always)]
        fn $f(self, o: Four) -> Four { Four(four::$f(self.0, o.0)) }
    })* };
}
sums!(Add add, Sub sub, Mul mul, Div div);
impl Four {
    #[inline(always)]
    pub fn new(v: [f32; 4]) -> Four {
        Four(four::get(&v))
    }
    #[inline(always)]
    pub fn all_of(self) -> [f32; 4] {
        let mut l = [0.0; 4];
        four::put(self.0, &mut l);
        l
    }
    /// (what is behind the point is cut off)
    #[inline(always)]
    pub fn bytes(self) -> [u8; 4] {
        four::bytes(self.0)
    }
    #[inline(always)]
    pub fn all(v: f32) -> Four {
        Four(four::all(v))
    }
    #[inline(always)]
    pub fn at(l: &[f32], n: usize) -> Four {
        Four(four::get(l[n..n + 4].try_into().unwrap()))
    }
    #[inline(always)]
    pub fn to(self, l: &mut [f32], n: usize) {
        four::put(self.0, (&mut l[n..n + 4]).try_into().unwrap())
    }
    #[inline(always)]
    pub fn max(self, o: Four) -> Four {
        Four(four::max(self.0, o.0))
    }
    #[inline(always)]
    pub fn min(self, o: Four) -> Four {
        Four(four::min(self.0, o.0))
    }
    #[inline(always)]
    pub fn abs(self) -> Four {
        self.max(Four::all(0.0) - self)
    }
    #[inline(always)]
    pub fn root(self) -> Four {
        Four(four::root(self.0))
    }
}

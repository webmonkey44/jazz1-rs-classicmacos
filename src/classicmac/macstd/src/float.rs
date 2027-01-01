//! Float methods that std adds and core lacks. floor, round and the
//! like come from core (core_float_math); sin, cos, exp and powf from
//! Retro68's C library (newlib libm).
unsafe extern "C" {
    fn sin(x: f64) -> f64;
    fn cos(x: f64) -> f64;
    fn exp(x: f64) -> f64;
    fn pow(x: f64, y: f64) -> f64;
    fn log(x: f64) -> f64;
}

pub trait FloatMath: Sized {
    fn sin(self) -> Self;
    fn cos(self) -> Self;
    fn exp(self) -> Self;
    fn exp2(self) -> Self;
    fn powf(self, y: Self) -> Self;
    fn ln(self) -> Self;
    fn floor(self) -> Self;
    fn ceil(self) -> Self;
    fn round(self) -> Self;
    fn trunc(self) -> Self;
    fn fract(self) -> Self;
    fn sqrt(self) -> Self;
    fn powi(self, n: i32) -> Self;
}

impl FloatMath for f64 {
    fn sin(self) -> f64 { unsafe { sin(self) } }
    fn cos(self) -> f64 { unsafe { cos(self) } }
    fn exp(self) -> f64 { unsafe { exp(self) } }
    fn exp2(self) -> f64 { unsafe { pow(2.0, self) } }
    fn powf(self, y: f64) -> f64 { unsafe { pow(self, y) } }
    fn ln(self) -> f64 { unsafe { log(self) } }
    fn floor(self) -> f64 { core::f64::math::floor(self) }
    fn ceil(self) -> f64 { core::f64::math::ceil(self) }
    fn round(self) -> f64 { core::f64::math::round(self) }
    fn trunc(self) -> f64 { core::f64::math::trunc(self) }
    fn fract(self) -> f64 { self - core::f64::math::trunc(self) }
    fn sqrt(self) -> f64 { core::f64::math::sqrt(self) }
    fn powi(self, n: i32) -> f64 { core::f64::math::powi(self, n) }
}

impl FloatMath for f32 {
    fn sin(self) -> f32 { (self as f64).sin() as f32 }
    fn cos(self) -> f32 { (self as f64).cos() as f32 }
    fn exp(self) -> f32 { (self as f64).exp() as f32 }
    fn exp2(self) -> f32 { (self as f64).exp2() as f32 }
    fn powf(self, y: f32) -> f32 { (self as f64).powf(y as f64) as f32 }
    fn ln(self) -> f32 { (self as f64).ln() as f32 }
    fn floor(self) -> f32 { core::f32::math::floor(self) }
    fn ceil(self) -> f32 { core::f32::math::ceil(self) }
    fn round(self) -> f32 { core::f32::math::round(self) }
    fn trunc(self) -> f32 { core::f32::math::trunc(self) }
    fn fract(self) -> f32 { self - core::f32::math::trunc(self) }
    fn sqrt(self) -> f32 { core::f32::math::sqrt(self) }
    fn powi(self, n: i32) -> f32 { core::f32::math::powi(self, n) }
}

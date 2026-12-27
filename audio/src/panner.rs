//! Web Audio API §1.27 The PannerNode Interface, §1.30 The StereoPannerNode Interface and §6 Spatialization/Panning: blink's stereo_panner.cc,
//! equal_power_panner.cc, distance_effect.cc, cone_effect.cc and panner_handler.cc.
//!
//! Residual. Not covered: `panningModel` "HRTF", which is panned with equal power. The next diff builds: the responses of a head for each
//! direction, of which Chrome has a set of its own. Absence shows as: a panner of that model whose samples are not Chrome's.

use crate::bus::{Bus, Channel, QUANTUM};
use math::{acos, cos, pow, sin};
use std::f64::consts::FRAC_PI_2;

/// How loud what comes in leaves at each side. `is_right`: of two channels the left one is what moves.
#[derive(Clone, Copy)]
struct Gains {
    left: f64,
    right: f64,
    is_right: bool,
}

fn pan(source: &Bus, out: &mut Bus, at: impl Fn(usize) -> Gains) {
    let [left, right] = &mut out.channels[..] else {
        unreachable!("a panner has two channels")
    };
    let (left, right) = (left.write(), right.write());
    let first = source.channels[0].read();
    let second = source.channels.get(1).map(Channel::read);
    for i in 0..QUANTUM {
        let gains = at(i);
        let own = f64::from(first[i]);
        let ends = match second {
            None => [own * gains.left, own * gains.right],
            Some(second) => {
                let other = f64::from(second[i]);
                match gains.is_right {
                    false => [own + other * gains.left, other * gains.right],
                    true => [own * gains.left, other + own * gains.right],
                }
            }
        };
        [left[i], right[i]] = ends.map(|v| v as f32);
    }
}

fn stereo(pan: f64, is_mono: bool) -> Gains {
    let place = match () {
        () if is_mono => pan * 0.5 + 0.5,
        () if pan <= 0.0 => pan + 1.0,
        () => pan,
    };
    let angle = place * FRAC_PI_2;
    Gains {
        left: cos(angle),
        right: sin(angle),
        is_right: pan > 0.0,
    }
}

/// `StereoPanner::PanWithSampleAccurateValues`.
pub fn each_to_side(source: &Bus, pans: &[f32; QUANTUM], out: &mut Bus) {
    let is_mono = source.len() == 1;
    pan(source, out, |i| {
        stereo(f64::from(pans[i]).clamp(-1.0, 1.0), is_mono)
    });
}

/// `StereoPanner::PanToTargetValue`, which goes by single floats.
pub fn to_side(source: &Bus, by: f32, out: &mut Bus) {
    let by = by.clamp(-1.0, 1.0);
    let is_mono = source.len() == 1;
    // What is added to the pan is one of its own kind but for that of one channel.
    let gains = match is_mono || by > 0.0 {
        true => stereo(f64::from(by), is_mono),
        false => stereo(f64::from(by + 1.0) - 1.0, false),
    };
    let (left, right) = (gains.left as f32, gains.right as f32);
    let [first, second] = &mut out.channels[..] else {
        unreachable!("a panner has two channels")
    };
    let (first, second) = (first.write(), second.write());
    let own = source.channels[0].read();
    let other = source.channels.get(1).map(Channel::read);
    for i in 0..QUANTUM {
        (first[i], second[i]) = match other {
            None => (own[i] * left, own[i] * right),
            Some(other) if by <= 0.0 => (own[i] + other[i] * left, other[i] * right),
            Some(other) => (own[i] * left, other[i] + own[i] * right),
        };
    }
}

pub type Vector = [f32; 3];

fn wide(v: Vector) -> [f64; 3] {
    v.map(f64::from)
}

fn dot(a: Vector, b: Vector) -> f32 {
    let (a, b) = (wide(a), wide(b));
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) as f32
}

fn length(v: Vector) -> f64 {
    let v = wide(v);
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn cross(a: Vector, b: Vector) -> Vector {
    let (a, b) = (wide(a), wide(b));
    let of = |i: usize, j: usize| (a[i] * b[j] - a[j] * b[i]) as f32;
    [of(1, 2), of(2, 0), of(0, 1)]
}

fn minus(a: Vector, b: Vector) -> Vector {
    [0, 1, 2].map(|i| a[i] - b[i])
}

/// `Vector3dF::GetNormalized`: of length one, or as it is where it has none.
fn normal(v: Vector) -> Option<Vector> {
    const LEAST: f64 = 1.0e-6;
    let whole = length(v);
    (whole >= LEAST).then(|| v.map(|side| side / whole as f32))
}

fn degrees(angle: f32) -> f32 {
    angle * 180.0 / std::f32::consts::PI
}

/// `AngleBetweenVectorsInDegrees`.
fn angle(a: Vector, b: Vector) -> f32 {
    let of = dot(a, b) / length(a) as f32 / length(b) as f32;
    let of = of.clamp(-1.0, 1.0);
    degrees(acos(f64::from(of)) as f32)
}

/// Who listens: `position`, `forward` and `up` of the AudioListener.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Listener {
    pub at: Vector,
    pub forward: Vector,
    pub up: Vector,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fades {
    Linear,
    Inverse,
    Exponential,
}

/// What a PannerNode says beside its parameters.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Setting {
    pub fades: Fades,
    pub near: f64,
    pub far: f64,
    pub rolloff: f64,
    /// `coneInnerAngle`, `coneOuterAngle` and `coneOuterGain`.
    pub cone: [f64; 3],
}

impl Setting {
    /// `DistanceEffect::Gain`.
    fn by_distance(&self, distance: f64) -> f64 {
        let (near, rolloff) = (self.near, self.rolloff);
        match self.fades {
            Fades::Linear => {
                let (least, most) = (near.min(self.far), near.max(self.far));
                if least == most {
                    return 1.0 - rolloff;
                }
                let distance = distance.clamp(least, most);
                1.0 - rolloff.clamp(0.0, 1.0) * (distance - least) / (most - least)
            }
            _ if near == 0.0 => 0.0,
            Fades::Inverse => near / (near + rolloff.max(0.0) * (distance.max(near) - near)),
            Fades::Exponential => pow(distance.max(near) / near, -rolloff.max(0.0)),
        }
    }

    /// `ConeEffect::Gain`.
    fn by_cone(&self, at: Vector, faces: Vector, listener: Vector) -> f64 {
        let [inner, outer, gain] = self.cone;
        if faces == [0.0; 3] || inner == 360.0 && outer == 360.0 {
            return 1.0;
        }
        let angle = f64::from(angle(minus(listener, at), faces)).abs();
        let (inner, outer) = (inner.abs() / 2.0, outer.abs() / 2.0);
        if angle <= inner {
            1.0
        } else if angle >= outer {
            gain
        } else {
            let part = (angle - inner) / (outer - inner);
            1.0 - part + gain * part
        }
    }

    /// `CalculateDistanceConeGain`.
    pub fn gain(&self, at: Vector, faces: Vector, listener: Vector) -> f32 {
        let distance = f64::from(length(minus(at, listener)) as f32);
        (self.by_distance(distance) * self.by_cone(at, faces, listener)) as f32
    }
}

/// `CalculateAzimuthElevation`, as far as an equal power panner asks: where a source is around who listens, in degrees to the right.
pub fn azimuth(at: Vector, listener: Listener) -> f64 {
    let Some(source) = normal(minus(at, listener.at)) else {
        return 0.0;
    };
    let right = cross(listener.forward, listener.up);
    let right = normal(right).unwrap_or(right);
    let forward = normal(listener.forward).unwrap_or(listener.forward);
    let up = cross(right, forward);
    let above = dot(source, up);
    let flat = minus(source, up.map(|side| side * above));
    let flat = normal(flat).unwrap_or(flat);
    let side = dot(flat, right).clamp(-1.0, 1.0);
    let turned = f64::from(degrees(acos(f64::from(side)) as f32));
    let turned = if turned.is_finite() { turned } else { 0.0 };
    let turned = match dot(flat, forward) < 0.0 {
        true => 360.0 - turned,
        false => turned,
    };
    match (0.0..=270.0).contains(&turned) {
        true => 90.0 - turned,
        false => 450.0 - turned,
    }
}

/// `EqualPowerPanner`.
fn around(azimuth: f64, is_mono: bool) -> Gains {
    let azimuth = azimuth.clamp(-180.0, 180.0);
    let azimuth = match azimuth {
        of if of < -90.0 => -180.0 - of,
        of if of > 90.0 => 180.0 - of,
        of => of,
    };
    let place = match () {
        () if is_mono => (azimuth + 90.0) / 180.0,
        () if azimuth <= 0.0 => (azimuth + 90.0) / 90.0,
        () => azimuth / 90.0,
    };
    Gains {
        left: cos(FRAC_PI_2 * place),
        right: sin(FRAC_PI_2 * place),
        is_right: azimuth > 0.0,
    }
}

/// Pans by one direction and one gain, or by those of each frame.
pub fn place(source: &Bus, all: &[(f64, f32)], out: &mut Bus) {
    let is_mono = source.len() == 1;
    let of = |i: usize| all[i.min(all.len() - 1)];
    let steady = around(all[0].0, is_mono);
    pan(source, out, |i| match all.len() {
        1 => steady,
        _ => around(of(i).0, is_mono),
    });
    for own in &mut out.channels {
        let own = own.write().iter_mut().enumerate();
        own.for_each(|(i, v)| *v *= of(i).1);
    }
}

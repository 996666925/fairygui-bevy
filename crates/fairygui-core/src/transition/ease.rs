//! 缓动函数。
//!
//! 类型编号与官方 `EaseType` 一致，因此描述里记录的类型可以直接使用。

// Author: Daniele Giardini - http://www.demigiant.com
// Created: 2014/07/19 14:11
//
// License Copyright (c) Daniele Giardini.
// This work is subject to the terms at http://dotween.demigiant.com/license.php
//
// =============================================================
// Contains Daniele Giardini's C# port of the easing equations created by Robert Penner
// (all easing equations except for Flash, InFlash, OutFlash, InOutFlash,
// which use some parts of Robert Penner's equations but were created by Daniele Giardini)
// http://robertpenner.com/easing, see license below:
// =============================================================
//
// TERMS OF USE - EASING EQUATIONS
//
// Open source under the BSD License.
//
// Copyright ? 2001 Robert Penner
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without modification,
// are permitted provided that the following conditions are met:
//
// - Redistributions of source code must retain the above copyright notice,
// this list of conditions and the following disclaimer.
// - Redistributions in binary form must reproduce the above copyright notice,
// this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.
// - Neither the name of the author nor the names of contributors may be used to endorse
// or promote products derived from this software without specific prior written permission.
// - THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
// AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO,
// THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED.
// IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
// LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT,
// STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE,
// EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

use std::f32::consts::PI;

/// 缓动类型编号。
pub type EaseType = i32;

/// 弹性与回弹类缓动使用的默认超调幅度。
const DEFAULT_AMPLITUDE: f32 = 1.70158;

/// 按类型计算缓动后的进度。
///
/// `time` 是已过去的时长，`duration` 是总时长，返回值在 0~1 之间
/// （弹性与回弹类会短暂超出这个范围，这是它们的特性）。
pub fn evaluate(ease_type: EaseType, time: f32, duration: f32) -> f32 {
    evaluate_with_parameters(ease_type, time, duration, DEFAULT_AMPLITUDE, 0.0)
}

/// Evaluate with native elastic amplitude/back overshoot and elastic period.
/// A zero period selects 0.3 * duration (0.45 for ElasticInOut).
/// Amplitudes below one use one for elastic curves; back curves use the value directly.
pub fn evaluate_with_parameters(
    ease_type: EaseType,
    time: f32,
    duration: f32,
    overshoot_or_amplitude: f32,
    period: f32,
) -> f32 {
    if duration <= 0.0 {
        return 1.0;
    }

    let t = (time / duration).clamp(0.0, 1.0);

    match ease_type {
        1 => 1.0 - (t * PI / 2.0).cos(),
        2 => (t * PI / 2.0).sin(),
        3 => -((PI * t).cos() - 1.0) / 2.0,

        4 => t * t,
        5 => -t * (t - 2.0),
        6 => {
            let t = t * 2.0;
            if t < 1.0 {
                t * t / 2.0
            } else {
                let t = t - 2.0;
                (t * t - 2.0) / -2.0
            }
        }

        7 => t * t * t,
        8 => {
            let t = t - 1.0;
            t * t * t + 1.0
        }
        9 => {
            let t = t * 2.0;
            if t < 1.0 {
                t * t * t / 2.0
            } else {
                let t = t - 2.0;
                (t * t * t + 2.0) / 2.0
            }
        }

        10 => t * t * t * t,
        11 => {
            let t = t - 1.0;
            1.0 - t * t * t * t
        }
        12 => {
            let t = t * 2.0;
            if t < 1.0 {
                t * t * t * t / 2.0
            } else {
                let t = t - 2.0;
                (t * t * t * t - 2.0) / -2.0
            }
        }

        13 => t * t * t * t * t,
        14 => {
            let t = t - 1.0;
            t * t * t * t * t + 1.0
        }
        15 => {
            let t = t * 2.0;
            if t < 1.0 {
                t * t * t * t * t / 2.0
            } else {
                let t = t - 2.0;
                (t * t * t * t * t + 2.0) / 2.0
            }
        }

        16 => {
            if t == 0.0 {
                0.0
            } else {
                2.0f32.powf(10.0 * (t - 1.0))
            }
        }
        17 => {
            if t == 1.0 {
                1.0
            } else {
                1.0 - 2.0f32.powf(-10.0 * t)
            }
        }
        18 => {
            if t == 0.0 {
                0.0
            } else if t == 1.0 {
                1.0
            } else {
                let t = t * 2.0;
                if t < 1.0 {
                    2.0f32.powf(10.0 * (t - 1.0)) / 2.0
                } else {
                    (2.0 - 2.0f32.powf(-10.0 * (t - 1.0))) / 2.0
                }
            }
        }

        19 => 1.0 - (1.0 - t * t).sqrt(),
        20 => (1.0 - (t - 1.0) * (t - 1.0)).sqrt(),
        21 => {
            let t = t * 2.0;
            if t < 1.0 {
                (1.0 - (1.0 - t * t).sqrt()) / 2.0
            } else {
                let t = t - 2.0;
                ((1.0 - t * t).sqrt() + 1.0) / 2.0
            }
        }

        22..=24 => elastic(t, duration, overshoot_or_amplitude, period, ease_type),

        25 => back_in(t, overshoot_or_amplitude),
        26 => back_out(t, overshoot_or_amplitude),
        27 => back_in_out(t, overshoot_or_amplitude),

        28 => 1.0 - bounce_out(1.0 - t),
        29 => bounce_out(t),
        30 => {
            if t < 0.5 {
                (1.0 - bounce_out(1.0 - t * 2.0)) / 2.0
            } else {
                bounce_out(t * 2.0 - 1.0) / 2.0 + 0.5
            }
        }

        0 => t,
        // Native Custom and unknown IDs fall back to QuadOut.
        _ => -t * (t - 2.0),
    }
}

fn elastic(t: f32, duration: f32, amplitude: f32, period: f32, kind: EaseType) -> f32 {
    if t == 0.0 || t == 1.0 {
        return t;
    }
    let period = if period == 0.0 {
        duration * if kind == 24 { 0.45 } else { 0.3 }
    } else {
        period
    };
    let (amplitude, phase) = if amplitude < 1.0 {
        (1.0, period / 4.0)
    } else {
        (amplitude, period / (2.0 * PI) * (1.0 / amplitude).asin())
    };
    let wave = |time: f32| ((time * duration - phase) * (2.0 * PI) / period).sin();
    match kind {
        22 => -amplitude * 2.0f32.powf(10.0 * (t - 1.0)) * wave(t - 1.0),
        23 => amplitude * 2.0f32.powf(-10.0 * t) * wave(t) + 1.0,
        _ => {
            let time = t * 2.0 - 1.0;
            if time < 0.0 {
                -0.5 * amplitude * 2.0f32.powf(10.0 * time) * wave(time)
            } else {
                0.5 * amplitude * 2.0f32.powf(-10.0 * time) * wave(time) + 1.0
            }
        }
    }
}

fn back_in(t: f32, overshoot: f32) -> f32 {
    t * t * ((overshoot + 1.0) * t - overshoot)
}

fn back_out(t: f32, overshoot: f32) -> f32 {
    let t = t - 1.0;
    t * t * ((overshoot + 1.0) * t + overshoot) + 1.0
}

fn back_in_out(t: f32, overshoot: f32) -> f32 {
    let overshoot = overshoot * 1.525;
    let t = t * 2.0;
    if t < 1.0 {
        (t * t * ((overshoot + 1.0) * t - overshoot)) / 2.0
    } else {
        let t = t - 2.0;
        (t * t * ((overshoot + 1.0) * t + overshoot) + 2.0) / 2.0
    }
}

fn bounce_out(t: f32) -> f32 {
    if t < 1.0 / 2.75 {
        7.5625 * t * t
    } else if t < 2.0 / 2.75 {
        let t = t - 1.5 / 2.75;
        7.5625 * t * t + 0.75
    } else if t < 2.5 / 2.75 {
        let t = t - 2.25 / 2.75;
        7.5625 * t * t + 0.9375
    } else {
        let t = t - 2.625 / 2.75;
        7.5625 * t * t + 0.984375
    }
}

#[cfg(test)]
#[path = "ease_reference_tests.rs"]
mod reference_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_are_always_reached() {
        for ease_type in 0..=30 {
            let start = evaluate(ease_type, 0.0, 1.0);
            let end = evaluate(ease_type, 1.0, 1.0);

            assert!(
                start.abs() < 1e-4,
                "类型 {ease_type} 的起点应当为 0，实际 {start}"
            );
            assert!(
                (end - 1.0).abs() < 1e-4,
                "类型 {ease_type} 的终点应当为 1，实际 {end}"
            );
        }
    }

    #[test]
    fn linear_matches_progress() {
        assert!((evaluate(0, 0.25, 1.0) - 0.25).abs() < 1e-6);
        assert!((evaluate(0, 0.75, 1.0) - 0.75).abs() < 1e-6);
    }

    #[test]
    fn quad_in_starts_slow() {
        // 二次缓入在前半段应当落后于线性。
        assert!(evaluate(4, 0.25, 1.0) < 0.25);
    }

    #[test]
    fn quad_out_starts_fast() {
        assert!(evaluate(5, 0.25, 1.0) > 0.25);
    }

    #[test]
    fn elastic_and_back_overshoot() {
        // 这两类会短暂越过终点，这是它们的特性而非缺陷。
        let peak = (0..=100)
            .map(|i| evaluate(26, i as f32 / 100.0, 1.0))
            .fold(f32::MIN, f32::max);
        assert!(peak > 1.0, "回弹类应当有超调");
    }

    #[test]
    fn zero_duration_finishes_immediately() {
        assert_eq!(evaluate(4, 0.0, 0.0), 1.0);
    }

    #[test]
    fn unknown_type_falls_back_to_native_quad_out() {
        assert!((evaluate(999, 0.3, 1.0) - 0.51).abs() < 1e-6);
    }

    #[test]
    fn progress_is_clamped_to_the_duration() {
        // 超出时长时不应继续外推。
        let beyond = evaluate(4, 5.0, 1.0);
        let at_end = evaluate(4, 1.0, 1.0);
        assert!((beyond - at_end).abs() < 1e-6);
    }
}

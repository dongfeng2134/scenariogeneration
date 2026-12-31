//! Three-clothoid G2 Hermite interpolation.
//!
//! This is a pure-Rust implementation of the G2 clothoid fit used by the
//! original OpenDRIVE generators. The formulation follows the three-arc
//! G2 Hermite solver described by Bertolazzi and Frego. It deliberately keeps
//! the calculation inside the engine so the Rust, Python and C ABI front
//! doors do not depend on a Python geometry package.

use std::f64::consts::PI;

const TAU: f64 = 2.0 * PI;
const SOLVER_TOLERANCE: f64 = 1e-10;
const G1_TOLERANCE: f64 = 1e-12;
const MAX_ITERATIONS: usize = 100;

/// One constant-curvature-rate clothoid segment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClothoidSegment {
    pub start_curvature: f64,
    pub end_curvature: f64,
    pub length: f64,
}

// Positive nodes and weights of the 16-point Gauss-Legendre rule on [-1, 1].
const GAUSS_LEGENDRE_NODES: [f64; 8] = [
    0.095_012_509_837_637_44,
    0.281_603_550_779_258_9,
    0.458_016_777_657_227_4,
    0.617_876_244_402_643_8,
    0.755_404_408_355_003,
    0.865_631_202_387_831_8,
    0.944_575_023_073_232_6,
    0.989_400_934_991_649_9,
];

const GAUSS_LEGENDRE_WEIGHTS: [f64; 8] = [
    0.189_450_610_455_068_5,
    0.182_603_415_044_923_6,
    0.169_156_519_395_002_54,
    0.149_595_988_816_576_73,
    0.124_628_971_255_533_87,
    0.095_158_511_682_492_78,
    0.062_253_523_938_647_89,
    0.027_152_459_411_754_095,
];

#[derive(Debug, Clone, Copy, Default)]
struct FresnelMoments {
    cosine: [f64; 3],
    sine: [f64; 3],
}

/// Computes `∫[0,1] t^k cos/sin(a t²/2 + b t + c) dt` for `k = 0..count`.
fn generalized_fresnel(count: usize, a: f64, b: f64, c: f64) -> FresnelMoments {
    debug_assert!((1..=3).contains(&count));
    let mut result = FresnelMoments::default();
    let phase_change = a.abs() + b.abs();
    let intervals = ((phase_change / 4.0).ceil() as usize).clamp(1, 512);
    let step = 1.0 / intervals as f64;
    for interval in 0..intervals {
        let left = interval as f64 * step;
        let right = left + step;
        let midpoint = 0.5 * (left + right);
        let half = 0.5 * (right - left);
        for index in 0..GAUSS_LEGENDRE_NODES.len() {
            for sign in [-1.0, 1.0] {
                let t = midpoint + sign * half * GAUSS_LEGENDRE_NODES[index];
                let phase = 0.5 * a * t * t + b * t + c;
                let cosine = phase.cos();
                let sine = phase.sin();
                let weight = half * GAUSS_LEGENDRE_WEIGHTS[index];
                let mut power = 1.0;
                for moment in 0..count {
                    result.cosine[moment] += weight * cosine * power;
                    result.sine[moment] += weight * sine * power;
                    power *= t;
                }
            }
        }
    }
    result
}

fn range_symmetric(mut angle: f64) -> f64 {
    angle %= TAU;
    while angle < -PI {
        angle += TAU;
    }
    while angle > PI {
        angle -= TAU;
    }
    angle
}

fn build_g1_normalized(
    start_x: f64,
    start_y: f64,
    start_heading: f64,
    end_x: f64,
    end_y: f64,
    end_heading: f64,
) -> Option<(f64, f64, f64)> {
    const COEFFICIENTS: [f64; 6] = [
        2.989_696_028_701_907,
        0.716_228_953_608_281,
        -0.458_969_738_821_509,
        -0.502_821_153_340_377,
        0.261_062_141_752_652,
        -0.045_854_475_238_709,
    ];
    let dx = end_x - start_x;
    let dy = end_y - start_y;
    let chord = dx.hypot(dy);
    if chord < 1e-15 || !chord.is_finite() {
        return None;
    }
    let phi = dy.atan2(dx);
    let phi0 = range_symmetric(start_heading - phi);
    let phi1 = range_symmetric(end_heading - phi);
    let delta = phi1 - phi0;

    let x = phi0 / PI;
    let y = phi1 / PI;
    let xy = x * y;
    let x2 = x * x;
    let y2 = y * y;
    let mut a = (phi0 + phi1)
        * (COEFFICIENTS[0]
            + xy * (COEFFICIENTS[1] + xy * COEFFICIENTS[2])
            + (COEFFICIENTS[3] + xy * COEFFICIENTS[4]) * (x2 + y2)
            + COEFFICIENTS[5] * (x2 * x2 + y2 * y2));

    for _ in 0..10 {
        let moments = generalized_fresnel(3, 2.0 * a, delta - a, phi0);
        let value = moments.sine[0];
        let derivative = moments.cosine[2] - moments.cosine[1];
        if derivative.abs() < 1e-15 || !derivative.is_finite() {
            return None;
        }
        a -= value / derivative;
        if value.abs() <= G1_TOLERANCE {
            break;
        }
    }
    if !a.is_finite() {
        return None;
    }
    let moments = generalized_fresnel(2, 2.0 * a, delta - a, phi0);
    if moments.cosine[0].abs() < 1e-15 {
        return None;
    }
    let length = chord / moments.cosine[0];
    if !length.is_finite() || length <= 0.0 {
        return None;
    }
    let start_curvature = (delta - a) / length;
    let curvature_rate = 2.0 * a / (length * length);
    Some((length, start_curvature, curvature_rate))
}

#[derive(Debug, Clone, Copy)]
struct G2Constants {
    c0: f64,
    c1: f64,
    c2: f64,
    c3: f64,
    c4: f64,
    c5: f64,
    c6: f64,
    c7: f64,
    c8: f64,
    c9: f64,
    c10: f64,
    c11: f64,
    c12: f64,
    c13: f64,
    c14: f64,
}

struct G2System {
    constants: G2Constants,
    s0: f64,
    s1: f64,
    k0: f64,
    k1: f64,
    th0: f64,
    th1: f64,
}

impl G2System {
    fn residuals_and_jacobian(&self, s_m: f64, th_m: f64) -> ([f64; 2], [[f64; 2]; 2]) {
        let c = &self.constants;
        let ds_m = 1.0 / (c.c13 + (c.c14 + s_m) * s_m);
        let ds_m_s_m = ds_m * s_m;
        let dk0 = ds_m * (c.c0 * th_m + s_m * (c.c1 * th_m + c.c2 - s_m * self.k0) + c.c3);
        let dk1 = ds_m * (c.c0 * th_m + s_m * (c.c4 * th_m + c.c5 + s_m * self.k1) + c.c6);
        let dk_m = ds_m_s_m * (th_m * (c.c7 - 2.0 * s_m) + c.c8 * s_m + c.c9);
        let k_m = ds_m_s_m * (c.c10 * th_m + c.c11 * s_m + c.c12);

        let first = generalized_fresnel(3, dk0, self.k0, self.th0);
        let last = generalized_fresnel(3, dk1, -self.k1, self.th1);
        let middle_plus = generalized_fresnel(3, dk_m, k_m, th_m);
        let middle_minus = generalized_fresnel(3, dk_m, -k_m, th_m);

        let t0 = middle_plus.cosine[0] + middle_minus.cosine[0];
        let t1 = middle_plus.sine[0] + middle_minus.sine[0];
        let residual = [
            self.s0 * first.cosine[0] + self.s1 * last.cosine[0] + s_m * t0 - 2.0,
            self.s0 * first.sine[0] + self.s1 * last.sine[0] + s_m * t1,
        ];

        let ds_m_squared = ds_m * ds_m;
        let g0 = -(2.0 * s_m + c.c14) * ds_m_squared;
        let g1 = (c.c13 - s_m * s_m) * ds_m_squared;
        let g2 = s_m * (s_m * c.c14 + 2.0 * c.c13) * ds_m_squared;

        let dk0_ds_m = (c.c0 * th_m + c.c3) * g0 + (c.c1 * th_m + c.c2) * g1 - self.k0 * g2;
        let dk1_ds_m = (c.c0 * th_m + c.c6) * g0 + (c.c4 * th_m + c.c5) * g1 + self.k1 * g2;
        let dk_m_ds_m = (c.c7 * th_m + c.c9) * g1 + (c.c8 - 2.0 * th_m) * g2;
        let k_m_ds_m = (c.c10 * th_m + c.c12) * g1 + c.c11 * g2;

        let dk0_dth_m = (c.c0 + c.c1 * s_m) * ds_m;
        let dk1_dth_m = (c.c0 + c.c4 * s_m) * ds_m;
        let dk_m_dth_m = (c.c7 - 2.0 * s_m) * ds_m_s_m;
        let k_m_dth_m = c.c10 * ds_m_s_m;

        let f0 = -0.5 * self.s0 * first.sine[2];
        let f1 = -0.5 * self.s1 * last.sine[2];
        let f2 = -0.5 * s_m * (middle_minus.sine[2] + middle_plus.sine[2]);
        let f3 = s_m * (middle_minus.sine[1] - middle_plus.sine[1]);
        let f4 = 0.5 * self.s0 * first.cosine[2];
        let f5 = 0.5 * self.s1 * last.cosine[2];
        let f6 = 0.5 * s_m * (middle_minus.cosine[2] + middle_plus.cosine[2]);
        let f7 = s_m * (middle_plus.cosine[1] - middle_minus.cosine[1]);

        let jacobian = [
            [
                f0 * dk0_ds_m + f1 * dk1_ds_m + f2 * dk_m_ds_m + f3 * k_m_ds_m + t0,
                f0 * dk0_dth_m + f1 * dk1_dth_m + f2 * dk_m_dth_m + f3 * k_m_dth_m - s_m * t1,
            ],
            [
                f4 * dk0_ds_m + f5 * dk1_ds_m + f6 * dk_m_ds_m + f7 * k_m_ds_m + t1,
                f4 * dk0_dth_m + f5 * dk1_dth_m + f6 * dk_m_dth_m + f7 * k_m_dth_m + s_m * t0,
            ],
        ];
        (residual, jacobian)
    }
}

/// Solves the G2 Hermite problem with three clothoid arcs.
///
/// The returned segments are ordered from the start pose to the end pose.
/// `None` is returned only for degenerate or non-convergent numerical input.
#[expect(clippy::too_many_arguments)]
pub fn solve_g2_clothoids(
    start_x: f64,
    start_y: f64,
    start_heading: f64,
    start_curvature: f64,
    end_x: f64,
    end_y: f64,
    end_heading: f64,
    end_curvature: f64,
) -> Option<[ClothoidSegment; 3]> {
    if [
        start_x,
        start_y,
        start_heading,
        start_curvature,
        end_x,
        end_y,
        end_heading,
        end_curvature,
    ]
    .iter()
    .any(|value| !value.is_finite())
    {
        return None;
    }
    let dx = end_x - start_x;
    let dy = end_y - start_y;
    let chord = dx.hypot(dy);
    if chord < 1e-12 {
        return None;
    }
    let phi = dy.atan2(dx);
    let scale = 2.0 / chord;
    let th0 = range_symmetric(start_heading - phi);
    let mut th1 = range_symmetric(end_heading - phi);
    let k0 = start_curvature / scale;
    let k1 = end_curvature / scale;

    let (guess_length, guess_k0, guess_rate) = build_g1_normalized(-1.0, 0.0, th0, 1.0, 0.0, th1)?;
    let guess_k1 = guess_k0 + guess_rate * guess_length;
    let rate_abs = guess_rate.abs();
    let l3 = guess_length / 3.0;
    let dmax = PI;
    let dmax_delta = PI / 8.0;

    let mut s0 = l3;
    let limit = 0.5 * (k0 - guess_k0).abs() / dmax_delta;
    if limit * s0 > 1.0 {
        s0 = 1.0 / limit;
    }
    let limit = (k0 + guess_k0).abs() + s0 * rate_abs;
    let limit = limit / (2.0 * dmax);
    if limit * s0 > 1.0 {
        s0 = 1.0 / limit;
    }

    let mut s1 = l3;
    let limit = 0.5 * (k1 - guess_k1).abs() / dmax_delta;
    if limit * s1 > 1.0 {
        s1 = 1.0 / limit;
    }
    let limit = (k1 + guess_k1).abs() + s1 * rate_abs;
    let limit = limit / (2.0 * dmax);
    if limit * s1 > 1.0 {
        s1 = 1.0 / limit;
    }

    let delta_heading = (th0 - th1).abs() / TAU;
    let angle_scale = (delta_heading.powi(4) * PI / 2.0).cos().powi(3);
    s0 *= angle_scale;
    s1 *= angle_scale;
    if s0 <= 0.0 || s1 <= 0.0 || !s0.is_finite() || !s1.is_finite() {
        return None;
    }

    let middle_guess = (3.0 * l3 - s0 - s1) / 2.0;
    let theta_m_guess =
        th0 + (s0 + middle_guess) * guess_k0 + 0.5 * (s0 + middle_guess).powi(2) * guess_rate;
    th1 = th0 + guess_length * (guess_k0 + 0.5 * guess_length * guess_rate);
    let scaled_k0 = k0 * s0;
    let scaled_k1 = k1 * s1;
    let t0 = 2.0 * th0 + scaled_k0;
    let t1 = 2.0 * th1 - scaled_k1;
    let c = G2Constants {
        c0: s0 * s1,
        c1: 2.0 * s0,
        c2: 0.25 * ((scaled_k1 - 6.0 * (scaled_k0 + th0) - 2.0 * th1) * s0 - 3.0 * scaled_k0 * s1),
        c3: -s0 * s1 * (scaled_k0 + th0),
        c4: 2.0 * s1,
        c5: 0.25 * ((6.0 * (scaled_k1 - th1) - scaled_k0 - 2.0 * th0) * s1 + 3.0 * scaled_k1 * s0),
        c6: s0 * s1 * (scaled_k1 - th1),
        c7: -0.5 * (s0 + s1),
        c8: th0 + th1 + 0.5 * (scaled_k0 - scaled_k1),
        c9: 0.25 * (t1 * s0 + t0 * s1),
        c10: 0.5 * (s1 - s0),
        c11: 0.5 * (th1 - th0) - 0.25 * (scaled_k0 + scaled_k1),
        c12: 0.25 * (t1 * s0 - t0 * s1),
        c13: 0.5 * s0 * s1,
        c14: 0.75 * (s0 + s1),
    };
    let system = G2System {
        constants: c,
        s0,
        s1,
        k0: scaled_k0,
        k1: scaled_k1,
        th0,
        th1,
    };

    let mut s_m = middle_guess;
    let mut th_m = theta_m_guess;
    let mut converged = false;
    for _ in 0..MAX_ITERATIONS {
        let (residual, jacobian) = system.residuals_and_jacobian(s_m, th_m);
        if residual[0].hypot(residual[1]) < SOLVER_TOLERANCE {
            converged = true;
            break;
        }
        let determinant = jacobian[0][0] * jacobian[1][1] - jacobian[0][1] * jacobian[1][0];
        if determinant.abs() < 1e-30 || !determinant.is_finite() {
            break;
        }
        let delta_s = (residual[0] * jacobian[1][1] - jacobian[0][1] * residual[1]) / determinant;
        let delta_theta =
            (jacobian[0][0] * residual[1] - residual[0] * jacobian[1][0]) / determinant;
        s_m -= delta_s;
        th_m -= delta_theta;
        if !s_m.is_finite() || !th_m.is_finite() {
            break;
        }
    }
    if !converged {
        return None;
    }

    let ds_m = 1.0 / (c.c13 + (c.c14 + s_m) * s_m);
    let ds_m_s_m = ds_m * s_m;
    let dk0 = ds_m * (c.c0 * th_m + s_m * (c.c1 * th_m + c.c2 - s_m * scaled_k0) + c.c3);
    let dk1 = ds_m * (c.c0 * th_m + s_m * (c.c4 * th_m + c.c5 + s_m * scaled_k1) + c.c6);
    let dk_m = ds_m_s_m * (th_m * (c.c7 - 2.0 * s_m) + c.c8 * s_m + c.c9);
    let k_m = ds_m_s_m * (c.c10 * th_m + c.c11 * s_m + c.c12);

    let length0 = s0 / scale;
    let length1 = s1 / scale;
    let middle_half_length = s_m / scale;
    let middle_length = 2.0 * middle_half_length;
    if length0 <= 0.0 || length1 <= 0.0 || middle_length <= 0.0 {
        return None;
    }
    let dk0 = dk0 * (scale / s0).powi(2);
    let dk1 = dk1 * (scale / s1).powi(2);
    let dk_m = dk_m * (scale / s_m).powi(2);
    let k_m = k_m * (scale / s_m);

    let segments = [
        ClothoidSegment {
            start_curvature,
            end_curvature: start_curvature + dk0 * length0,
            length: length0,
        },
        ClothoidSegment {
            start_curvature: k_m - dk_m * middle_half_length,
            end_curvature: k_m + dk_m * middle_half_length,
            length: middle_length,
        },
        ClothoidSegment {
            start_curvature: end_curvature - dk1 * length1,
            end_curvature,
            length: length1,
        },
    ];
    if segments.iter().any(|segment| {
        !segment.start_curvature.is_finite()
            || !segment.end_curvature.is_finite()
            || !segment.length.is_finite()
    }) {
        None
    } else {
        Some(segments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn solves_reference_g2_curve() {
        let segments = solve_g2_clothoids(0.0, 0.0, 0.0, 1e-9, 20.0, 20.0, 0.0, 1e-9).unwrap();
        let expected = [
            (1e-9, 0.172_865_157_245_541_83, 5.043_067_901_674_69),
            (
                0.172_865_157_245_541_83,
                -0.172_865_158_032_549,
                21.997_950_013_487_454,
            ),
            (-0.172_865_158_032_549, 1e-9, 5.043_067_836_911_273),
        ];
        for (segment, (start, end, length)) in segments.iter().zip(expected) {
            assert_close(segment.start_curvature, start, 1e-9);
            assert_close(segment.end_curvature, end, 1e-9);
            assert_close(segment.length, length, 1e-8);
        }
    }
}

//! The small amount of matrix arithmetic the RAW colour step needs.

pub type Mat3 = [[f32; 3]; 3];

/// Linear sRGB to CIE XYZ (D65).
const SRGB_TO_XYZ: Mat3 = [
    [0.412_453, 0.357_580, 0.180_423],
    [0.212_671, 0.715_160, 0.072_169],
    [0.019_334, 0.119_193, 0.950_227],
];

pub fn mul(a: &Mat3, b: &Mat3) -> Mat3 {
    let mut out = [[0.0; 3]; 3];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    out
}

/// The inverse, or `None` for a matrix that has none.
pub fn invert(m: &Mat3) -> Option<Mat3> {
    let cof =
        |r1: usize, r2: usize, c1: usize, c2: usize| m[r1][c1] * m[r2][c2] - m[r1][c2] * m[r2][c1];
    let det = m[0][0] * cof(1, 2, 1, 2) - m[0][1] * cof(1, 2, 0, 2) + m[0][2] * cof(1, 2, 0, 1);
    if !det.is_finite() || det.abs() < 1e-12 {
        return None;
    }
    let d = 1.0 / det;
    Some([
        [
            cof(1, 2, 1, 2) * d,
            -cof(0, 2, 1, 2) * d,
            cof(0, 1, 1, 2) * d,
        ],
        [
            -cof(1, 2, 0, 2) * d,
            cof(0, 2, 0, 2) * d,
            -cof(0, 1, 0, 2) * d,
        ],
        [
            cof(1, 2, 0, 1) * d,
            -cof(0, 2, 0, 1) * d,
            cof(0, 1, 0, 1) * d,
        ],
    ])
}

/// The matrix that takes white-balanced camera values to linear sRGB, from the
/// camera's XYZ-to-camera matrix, the way dcraw does it: each row of the
/// camera-from-sRGB matrix is scaled to add up to 1, so that a camera value of
/// (1, 1, 1) is white, and the result is inverted. `None` when the matrix is
/// unusable; callers then use no colour correction.
pub fn camera_to_srgb(xyz_to_cam: &Mat3) -> Option<Mat3> {
    let mut cam_from_srgb = mul(xyz_to_cam, &SRGB_TO_XYZ);
    for row in &mut cam_from_srgb {
        let sum: f32 = row.iter().sum();
        if !sum.is_finite() || sum.abs() < 1e-6 {
            return None;
        }
        row.iter_mut().for_each(|v| *v /= sum);
    }
    invert(&cam_from_srgb)
}

/// Red, green and blue multipliers that make daylight (D65) white, worked out
/// from the camera matrix, for files that carry no white balance of their own.
/// A camera sees sRGB white as the sum of each row of its camera-from-sRGB
/// matrix; the multipliers undo that. Scaled so that green is 1.
pub fn daylight_balance(xyz_to_cam: &Mat3) -> Option<[f32; 3]> {
    let cam_from_srgb = mul(xyz_to_cam, &SRGB_TO_XYZ);
    let sums = cam_from_srgb.map(|row| row.iter().sum::<f32>());
    if sums.iter().any(|s| !s.is_finite() || *s <= 1e-6) {
        return None;
    }
    Some([sums[1] / sums[0], 1.0, sums[1] / sums[2]])
}

pub const IDENTITY: Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &Mat3, b: &Mat3) -> bool {
        a.iter()
            .flatten()
            .zip(b.iter().flatten())
            .all(|(x, y)| (x - y).abs() < 1e-4)
    }

    #[test]
    fn a_matrix_times_its_inverse_is_the_identity() {
        let m = [[2.0, 0.5, 0.1], [0.3, 1.5, 0.2], [0.0, 0.4, 1.8]];
        assert!(close(&mul(&m, &invert(&m).unwrap_or(IDENTITY)), &IDENTITY));
    }

    #[test]
    fn a_singular_matrix_has_no_inverse() {
        assert!(invert(&[[1.0, 2.0, 3.0], [2.0, 4.0, 6.0], [0.0, 0.0, 1.0]]).is_none());
    }

    #[test]
    fn a_camera_with_srgb_primaries_needs_no_correction() {
        let xyz_to_srgb = invert(&SRGB_TO_XYZ).unwrap_or(IDENTITY);
        let fix = camera_to_srgb(&xyz_to_srgb).unwrap_or([[0.0; 3]; 3]);
        assert!(close(&fix, &IDENTITY), "{fix:?}");
    }

    #[test]
    fn camera_white_stays_white() {
        // A matrix in the style of a real camera's.
        let xyz_to_cam = [
            [0.8198, -0.2239, -0.0724],
            [-0.4871, 1.2008, 0.3196],
            [-0.1181, 0.2012, 0.7937],
        ];
        let fix = camera_to_srgb(&xyz_to_cam).unwrap_or([[0.0; 3]; 3]);
        for row in fix {
            assert!((row.iter().sum::<f32>() - 1.0).abs() < 1e-3, "{row:?}");
        }
    }

    #[test]
    fn daylight_balance_makes_the_cameras_white_neutral() {
        let xyz_to_cam = [
            [0.8198, -0.2239, -0.0724],
            [-0.4871, 1.2008, 0.3196],
            [-0.1181, 0.2012, 0.7937],
        ];
        let cam_white = mul(&xyz_to_cam, &SRGB_TO_XYZ).map(|r| r.iter().sum::<f32>());
        let m = daylight_balance(&xyz_to_cam).unwrap_or([0.0; 3]);
        let balanced: Vec<f32> = (0..3).map(|i| cam_white[i] * m[i]).collect();
        assert!(
            balanced.iter().all(|v| (v - balanced[1]).abs() < 1e-4),
            "{balanced:?}"
        );
        assert!(daylight_balance(&[[0.0; 3]; 3]).is_none());
    }

    #[test]
    fn a_zero_matrix_is_refused() {
        assert!(camera_to_srgb(&[[0.0; 3]; 3]).is_none());
    }
}

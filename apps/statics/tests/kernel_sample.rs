//! Kernel's drone sample ships the frame arm as files, so Kernel does not carry Statics. They are what Statics makes.
//! QUARTER_SAMPLE_OUT=FOLDER writes them there instead of comparing.


/// The corners of an STL file, three for each triangle.
fn corners(stl: &[u8]) -> Vec<[f64; 3]> {
    let number = |t: &[u8], i: usize| f64::from(f32::from_le_bytes([t[4 * i], t[4 * i + 1], t[4 * i + 2], t[4 * i + 3]]));
    // The first three numbers of a triangle are its normal.
    stl[84..].chunks_exact(50).flat_map(|t| (1..4).map(move |k| [number(t, 3 * k), number(t, 3 * k + 1), number(t, 3 * k + 2)])).collect()
}

/// The area of the skin and the volume inside it.
fn size(corners: &[[f64; 3]]) -> (f64, f64) {
    corners.chunks_exact(3).fold((0., 0.), |(area, volume), t| {
        let (u, v): ([f64; 3], [f64; 3]) = (std::array::from_fn(|i| t[1][i] - t[0][i]), std::array::from_fn(|i| t[2][i] - t[0][i]));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        (area + n.iter().map(|x| x * x).sum::<f64>().sqrt() / 2., volume + (0..3).map(|i| t[0][i] * n[i]).sum::<f64>() / 6.)
    })
}

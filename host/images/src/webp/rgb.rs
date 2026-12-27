//! The colours of a lossy picture's samples, those of chroma between their places: libwebp's upsampling.c and yuv.h.

use super::lossy::Planes;

/// A row of a chroma plane at twice its width, by the row that is nearer and the one that is farther.
fn between(near: &[u8], far: &[u8], count: usize) -> impl Iterator<Item = i32> {
    let at = |row: &[u8], i: usize| i32::from(row[i]);
    let ends = (3 * at(near, 0) + at(far, 0) + 2) >> 2;
    let pairs = (1..near.len()).flat_map(move |i| {
        let [near_left, near_right] = [at(near, i - 1), at(near, i)];
        let [far_left, far_right] = [at(far, i - 1), at(far, i)];
        let all = near_left + near_right + far_left + far_right + 8;
        let falling = (all + 2 * (near_right + far_left)) >> 3;
        let rising = (all + 2 * (near_left + far_right)) >> 3;
        [(falling + near_left) >> 1, (rising + near_right) >> 1]
    });
    let last = near.len() - 1;
    let last = (3 * at(near, last) + at(far, last) + 2) >> 2;
    let all = std::iter::once(ends).chain(pairs).chain([last]);
    all.take(count)
}

fn color(luma: i32, u: i32, v: i32) -> [u8; 3] {
    let part = |of: i32, by: i32| (of * by) >> 8;
    let luma = part(luma, 19077);
    let [red, green, blue] = [
        luma + part(v, 26149) - 14234,
        luma - part(u, 6419) - part(v, 13320) + 8708,
        luma + part(u, 33050) - 17685,
    ];
    [red, green, blue].map(|of| (of >> 6).clamp(0, 255) as u8)
}

/// One row of a picture of so many rows, opaque.
pub fn row(planes: &Planes, at: usize, down: usize, to: &mut [u8]) {
    let to = to.as_chunks_mut::<4>().0;
    let (count, stride) = (to.len(), planes.across / 2);
    let wide = count.div_ceil(2);
    let near = at / 2;
    // The first row has none before it, and the last of an even number none behind it.
    let far = match at % 2 {
        0 => near.saturating_sub(1),
        _ => (near + 1).min(down.div_ceil(2) - 1),
    };
    let row = |plane: &'_ [u8], at: usize| plane[at * stride..][..wide].to_vec();
    let [u, v] = planes
        .chroma
        .each_ref()
        .map(|plane| [row(plane, near), row(plane, far)]);
    let u = between(&u[0], &u[1], count).collect::<Vec<_>>();
    let v = between(&v[0], &v[1], count);
    let luma = &planes.luma[at * planes.across..][..count];
    for (((to, luma), u), v) in to.iter_mut().zip(luma).zip(u).zip(v) {
        let [r, g, b] = color((*luma).into(), u, v);
        *to = [r, g, b, 255];
    }
}

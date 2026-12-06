// SPDX-License-Identifier: GPL-3.0-only
//! Exact outer-layer geometry for the 256px atlas slots of Horizon f1bb66f.
//! Positions are in model units. UVs address the original skin.
type Vec3 = [f32; 3];
type Vertex = [f32; 5];

fn unit(vector: Vec3) -> Option<Vec3> {
    let length = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
    (length.is_finite() && length > 0.).then(|| vector.map(|v| v / length))
}

// One sentinel row on either side removes neighbour bounds checks.
pub struct FacePlan {
    rows: [u64; 50],
    height: usize,
    merge_rows: bool,
    origin: [usize; 2],
    a: Vertex,
    du: Vec3,
    dv: Vec3,
    normal: Vec3,
    lift: Vec3,
    right: Vec3,
    down: Vec3,
}

impl FacePlan {
    pub fn new(vertices: &[Vertex; 4], normal: Vec3, rgba: &[u8], depth: f32) -> Option<Self> {
        const SIZE: usize = 256;
        if rgba.len() != SIZE * SIZE * 4 || !depth.is_finite() {
            return None;
        }
        let Some(n) = unit(normal) else { return None };
        let mut uv = [[0usize; 2]; 4];
        for (vertex, coord) in vertices.iter().zip(&mut uv) {
            if !vertex.iter().all(|v| v.is_finite()) {
                return None;
            }
            for axis in 0..2 {
                let texel = vertex[3 + axis] * SIZE as f32;
                if !(0.0..=256.).contains(&texel) || (texel - texel.round()).abs() > 0.0001 {
                    return None;
                }
                coord[axis] = texel.round() as usize;
            }
        }
        let [x0, y0] = uv
            .iter()
            .fold([SIZE; 2], |[x, y], p| [x.min(p[0]), y.min(p[1])]);
        let [x1, y1] = uv
            .iter()
            .fold([0; 2], |[x, y], p| [x.max(p[0]), y.max(p[1])]);
        let (width, height) = (x1 - x0, y1 - y0);
        // The longest face on a vanilla outer arm, leg or jacket is 12 model pixels.
        if !(1..=48).contains(&width) || !(1..=48).contains(&height) {
            return None;
        }
        let corner = |xy| uv.iter().position(|p| *p == xy).map(|i| vertices[i]);
        let (Some(a), Some(b), Some(c), Some(d)) = (
            corner([x0, y0]),
            corner([x1, y0]),
            corner([x0, y1]),
            corner([x1, y1]),
        ) else {
            return None;
        };
        let du: Vec3 = std::array::from_fn(|i| (b[i] - a[i]) / width as f32);
        let dv: Vec3 = std::array::from_fn(|i| (c[i] - a[i]) / height as f32);
        if (0..3).any(|i| (d[i] - (b[i] + c[i] - a[i])).abs() > 0.0001) {
            return None;
        }
        let (Some(right), Some(down)) = (unit(du), unit(dv)) else {
            return None;
        };
        let mut rows = [0u64; 50];
        // Fractional texels retain the original row strips and draw order.
        let mut merge_rows = true;
        for (y, bits) in rows[1..=height].iter_mut().enumerate() {
            let start = ((y0 + y) * SIZE + x0) * 4;
            for (x, pixel) in rgba[start..start + width * 4].chunks_exact(4).enumerate() {
                let alpha = pixel[3];
                *bits |= u64::from(alpha > 8) << x;
                merge_rows &= !(9..255).contains(&alpha);
            }
        }
        Some(Self {
            rows,
            height,
            merge_rows,
            origin: [x0, y0],
            a,
            du,
            dv,
            normal,
            lift: n.map(|v| v * depth),
            right,
            down,
        })
    }

    // The same masks drive reservation and emission. Perimeter edges retain
    // a separate quad and the original centre UV of their owning texel.
    fn borders(&self, y: usize) -> [u64; 4] {
        let row = self.rows[y + 1];
        [
            row & !(row << 1),
            row & !(row >> 1),
            row & !self.rows[y],
            row & !self.rows[y + 2],
        ]
    }

    pub fn polygon_count(&self) -> usize {
        let mut count = 0;
        for y in 0..self.height {
            let edges = self.borders(y);
            count += edges.iter().map(|b| b.count_ones() as usize).sum::<usize>();
            if !self.merge_rows || self.rows[y + 1] != self.rows[y + 2] {
                count += edges[1].count_ones() as usize;
            }
        }
        count
    }

    pub fn emit(&self, mut emit: impl FnMut(Vec3, [Vertex; 4])) {
        let mut first_y = 0;
        for y in 0..self.height {
            let row = self.rows[y + 1];
            let end_band = !self.merge_rows || row != self.rows[y + 2];
            let [left, right, up, down] = self.borders(y);
            let mut work = left | right | up | down;
            while work != 0 {
                let x = work.trailing_zeros() as usize;
                let bit = 1u64 << x;
                work &= work - 1;
                let pos = |i: usize, j: usize| -> Vec3 {
                    std::array::from_fn(|k| {
                        self.a[k] + self.du[k] * i as f32 + self.dv[k] * j as f32
                    })
                };
                let vertex = |p: Vec3, lifted: bool, u: f32, v: f32| {
                    let q = if lifted {
                        std::array::from_fn(|k| p[k] + self.lift[k])
                    } else {
                        p
                    };
                    [q[0], q[1], q[2], u, v]
                };
                let u = (self.origin[0] + x) as f32 / 256. + 0.5 / 256.;
                let v = (self.origin[1] + y) as f32 / 256. + 0.5 / 256.;
                let mut edge = |n: Vec3, p: Vec3, q: Vec3| {
                    emit(
                        n,
                        [
                            vertex(p, false, u, v),
                            vertex(q, false, u, v),
                            vertex(q, true, u, v),
                            vertex(p, true, u, v),
                        ],
                    )
                };
                if left & bit != 0 {
                    edge(self.right.map(|c| -c), pos(x, y), pos(x, y + 1));
                }
                if right & bit != 0 {
                    edge(self.right, pos(x + 1, y + 1), pos(x + 1, y));
                }
                if up & bit != 0 {
                    edge(self.down.map(|c| -c), pos(x + 1, y), pos(x, y));
                }
                if down & bit != 0 {
                    edge(self.down, pos(x, y + 1), pos(x + 1, y + 1));
                }
                if end_band && right & bit != 0 {
                    let end = x + 1;
                    let start = end - (row << (63 - x)).leading_ones() as usize;
                    let top = |i, j| {
                        vertex(
                            pos(i, j),
                            true,
                            (self.origin[0] + i) as f32 / 256.,
                            (self.origin[1] + j) as f32 / 256.,
                        )
                    };
                    emit(
                        self.normal,
                        [
                            top(start, first_y),
                            top(end, first_y),
                            top(end, y + 1),
                            top(start, y + 1),
                        ],
                    );
                }
            }
            if end_band {
                first_y = y + 1;
            }
        }
    }
}

pub fn extrude_face_256(
    vertices: &[Vertex; 4],
    normal: Vec3,
    rgba: &[u8],
    depth: f32,
    emit: impl FnMut(Vec3, [Vertex; 4]),
) -> bool {
    let Some(plan) = FacePlan::new(vertices, normal, rgba, depth) else {
        return false;
    };
    plan.emit(emit);
    true
}
#[cfg(test)]
#[path = "hd_face_tests.rs"]
mod tests;

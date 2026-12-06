use super::extrude_face_256;

// Mirrored X axis and a 48-texel-tall sleeve face with nonzero UV origin.
const FACE: [[f32; 5]; 4] = [
    [4., 0., 2., 0.5, 0.25],
    [0., 0., 2., 0.5625, 0.25],
    [0., 12., 2., 0.5625, 0.4375],
    [4., 12., 2., 0.5, 0.4375],
];

#[test]
fn long_face_preserves_native_hole_threshold_uv_and_depth() {
    let mut rgba = vec![0; 256 * 256 * 4];
    for (x, a) in [(128, 255), (129, 8), (130, 9), (131, 127)] {
        rgba[(111 * 256 + x) * 4 + 3] = a;
    }
    let mut tops = Vec::new();
    let mut walls = Vec::new();
    assert!(extrude_face_256(
        &FACE,
        [0., 0., 1.],
        &rgba,
        1.,
        |normal, q| {
            if normal == [0., 0., 1.] {
                tops.push(q)
            } else {
                walls.push((normal, q))
            }
        }
    ));
    assert_eq!((tops.len(), walls.len()), (2, 10)); // one single texel and one two-texel run
    assert_eq!(tops[0][0], [4., 11.75, 3., 0.5, 111. / 256.]);
    assert_eq!(tops[0][2], [3.75, 12., 3., 129. / 256., 112. / 256.]);
    assert_eq!(tops[1][0][3], 130. / 256.);
    assert_eq!(tops[1][2][3], 132. / 256.);
    assert!(
        walls
            .iter()
            .any(|(n, q)| *n == [1., 0., 0.] && q[0][0] == 4.)
    );
    assert!(
        walls
            .iter()
            .all(|(_, q)| q[0][3..] == q[3][3..] && q[0][2] == 2. && q[3][2] == 3.)
    );
}

#[test]
fn full_face_has_only_perimeter_walls_and_blank_face_emits_nothing() {
    for (alpha, expected) in [(0, 0), (255, 1 + 2 * (16 + 48)), (127, 48 + 2 * (16 + 48))] {
        let rgba = vec![alpha; 256 * 256 * 4];
        let mut count = 0;
        assert!(extrude_face_256(&FACE, [0., 0., 1.], &rgba, 1., |_, _| {
            count += 1
        }));
        assert_eq!(count, expected);
    }
}

#[test]
fn invalid_face_or_buffer_leaves_original_polygon_to_host() {
    let rgba = vec![0; 256 * 256 * 4];
    let mut invalid = FACE;
    invalid[2][3] = 0.51;
    for (face, pixels) in [(&invalid, &rgba[..]), (&FACE, &rgba[..32])] {
        assert!(!extrude_face_256(
            face,
            [0., 0., 1.],
            pixels,
            1.,
            |_, _| panic!("unexpected output")
        ));
    }
}

#[test]
fn rectangles_keep_each_painted_texel_and_exact_exposed_edges() {
    use super::FacePlan;
    for (mask, w, h, pixels) in masks::cases() {
        let u = w as f32 / 256.;
        let v = h as f32 / 256.;
        let face = [
            [0., 0., 0., 0., 0.],
            [w as f32, 0., 0., u, 0.],
            [w as f32, h as f32, 0., u, v],
            [0., h as f32, 0., 0., v],
        ];
        let plan = FacePlan::new(&face, [0., 0., 1.], &pixels, 1.).unwrap();
        let mut coverage = vec![0u8; w * h];
        let mut walls = vec![[0u8; 4]; w * h];
        let mut count = 0;
        plan.emit(|n, q| {
            count += 1;
            if n == [0., 0., 1.] {
                for v in q {
                    assert_eq!(v, [v[3] * 256., v[4] * 256., 1., v[3], v[4]]);
                }
                for y in q[0][1] as usize..q[2][1] as usize {
                    for x in q[0][0] as usize..q[2][0] as usize {
                        coverage[y * w + x] += 1;
                    }
                }
            } else {
                let x = (q[0][3] * 256.) as usize;
                let y = (q[0][4] * 256.) as usize;
                let side = [[-1., 0., 0.], [1., 0., 0.], [0., -1., 0.], [0., 1., 0.]]
                    .iter()
                    .position(|s| *s == n)
                    .unwrap();
                assert!(
                    q.iter()
                        .all(|v| v[3] * 256. == x as f32 + 0.5 && v[4] * 256. == y as f32 + 0.5)
                );
                let (x, y) = (x as i32, y as i32);
                let bounds = [
                    [(x, y), (x, y + 1)],
                    [(x + 1, y + 1), (x + 1, y)],
                    [(x + 1, y), (x, y)],
                    [(x, y + 1), (x + 1, y + 1)],
                ][side];
                for (i, (ex, ey)) in [bounds[0], bounds[1], bounds[1], bounds[0]]
                    .into_iter()
                    .enumerate()
                {
                    assert_eq!(
                        [q[i][0], q[i][1], q[i][2]],
                        [ex as f32, ey as f32, if i >= 2 { 1. } else { 0. }]
                    );
                }
                walls[y as usize * w + x as usize][side] += 1;
            }
        });
        assert_eq!(count, plan.polygon_count(), "{mask}");
        let painted = |x: isize, y: isize| {
            x >= 0
                && y >= 0
                && x < w as isize
                && y < h as isize
                && pixels[(y as usize * 256 + x as usize) * 4 + 3] > 8
        };
        for y in 0..h {
            for x in 0..w {
                let p = painted(x as isize, y as isize);
                assert_eq!(coverage[y * w + x], p as u8, "{mask} {x},{y}");
                let expected = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                    .map(|(dx, dy)| (p && !painted(x as isize + dx, y as isize + dy)) as u8);
                assert_eq!(walls[y * w + x], expected, "{mask} {x},{y}");
            }
        }
    }
}

#[path = "geometry_masks.rs"]
mod masks;

#[test]
fn sleeves_sample_their_own_uv_on_classic_and_slim_models() {
    // Top faces in the prepared f1bb66f entity-models.json, left then right.
    let faces: [([[f32; 5]; 4], usize, usize); 4] = [
        (
            [
                [3.25, -2.25, 2.25, 0.875, 0.75],
                [-1.25, -2.25, 2.25, 0.8125, 0.75],
                [-1.25, -2.25, -2.25, 0.8125, 0.8125],
                [3.25, -2.25, -2.25, 0.875, 0.8125],
            ],
            208,
            192,
        ),
        (
            [
                [1.25, -2.25, 2.25, 0.75, 0.5],
                [-3.25, -2.25, 2.25, 0.6875, 0.5],
                [-3.25, -2.25, -2.25, 0.6875, 0.5625],
                [1.25, -2.25, -2.25, 0.75, 0.5625],
            ],
            176,
            128,
        ),
        (
            [
                [2.25, -2.25, 2.25, 0.859375, 0.75],
                [-1.25, -2.25, 2.25, 0.8125, 0.75],
                [-1.25, -2.25, -2.25, 0.8125, 0.8125],
                [2.25, -2.25, -2.25, 0.859375, 0.8125],
            ],
            208,
            192,
        ),
        (
            [
                [1.25, -2.25, 2.25, 0.734375, 0.5],
                [-2.25, -2.25, 2.25, 0.6875, 0.5],
                [-2.25, -2.25, -2.25, 0.6875, 0.5625],
                [1.25, -2.25, -2.25, 0.734375, 0.5625],
            ],
            176,
            128,
        ),
    ];
    for (face, x, y) in faces {
        let mut pixels = vec![0; 256 * 256 * 4];
        pixels[(y * 256 + x) * 4 + 3] = 255;
        let mut tops = 0;
        let mut sides = 0;
        assert!(extrude_face_256(
            &face,
            [0., -1., 0.],
            &pixels,
            1.,
            |normal, quad| {
                if normal == [0., -1., 0.] {
                    tops += 1;
                    for v in quad {
                        assert!((x as f32..=x as f32 + 1.).contains(&(v[3] * 256.)));
                        assert!((y as f32..=y as f32 + 1.).contains(&(v[4] * 256.)));
                    }
                } else {
                    sides += 1;
                    for v in quad {
                        assert_eq!([v[3] * 256., v[4] * 256.], [x as f32 + 0.5, y as f32 + 0.5]);
                    }
                }
            }
        ));
        assert_eq!((tops, sides), (1, 4));
    }
}

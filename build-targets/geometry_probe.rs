// SPDX-License-Identifier: GPL-3.0-only
//! Run in each version tree with rustc -O. Pass --cfg optimized for 0.2.6.5.
#[path = "../src/horizon/hd_face.rs"]
mod face;
#[path = "../src/horizon/geometry_masks.rs"]
mod masks;
use std::{hint::black_box, time::Instant};
#[allow(dead_code)]
struct Polygon {
    vertices: [[f32; 5]; 4],
    normal: [f32; 3],
    cull_back: bool,
}
fn main() {
    println!("mask,width,height,tops,walls,allocations,capacity_bytes,len_bytes,median_ns");
    for (label, width, height, pixels) in masks::cases() {
        let u = width as f32 / 256.;
        let v = height as f32 / 256.;
        let vertices = [
            [0., 0., 0., 0., 0.],
            [12., 0., 0., u, 0.],
            [12., 12., 0., u, v],
            [0., 12., 0., 0., v],
        ];
        let run = || {
            let mut mesh = Vec::<Polygon>::new();
            let mut allocations = 0;
            #[cfg(optimized)]
            let plan =
                face::FacePlan::new(&vertices, [0., 0., 1.], black_box(&pixels), 1.).unwrap();
            #[cfg(optimized)]
            {
                mesh.reserve_exact(plan.polygon_count());
                allocations += usize::from(mesh.capacity() > 0);
            }
            let mut emit = |normal, vertices| {
                let cap = mesh.capacity();
                mesh.push(Polygon {
                    vertices,
                    normal,
                    cull_back: false,
                });
                allocations += usize::from(cap != mesh.capacity());
            };
            #[cfg(optimized)]
            plan.emit(&mut emit);
            #[cfg(not(optimized))]
            assert!(face::extrude_face_256(
                &vertices,
                [0., 0., 1.],
                black_box(&pixels),
                1.,
                &mut emit
            ));
            (mesh, allocations)
        };
        let (mesh, alloc) = run();
        let tops = mesh.iter().filter(|p| p.normal == [0., 0., 1.]).count();
        let mut timings = Vec::new();
        for _ in 0..11 {
            let start = Instant::now();
            for _ in 0..50 {
                black_box(run());
            }
            timings.push(start.elapsed().as_nanos() / 50);
        }
        timings.sort_unstable();
        println!(
            "{label},{width},{height},{tops},{},{alloc},{},{},{}",
            mesh.len() - tops,
            mesh.capacity() * size_of::<Polygon>(),
            mesh.len() * size_of::<Polygon>(),
            timings[5]
        );
    }
}

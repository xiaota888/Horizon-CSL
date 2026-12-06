// SPDX-License-Identifier: GPL-3.0-only
//! CPU-only benchmark. Input is the 72 outer faces exported from 26.3.
#[allow(dead_code)]
#[path = "../src/horizon/hd_face.rs"]
mod face;
#[allow(dead_code)]
#[path = "../src/horizon/live_geometry.rs"]
mod geometry;
use std::{fs, sync::Arc, time::Instant};
type Vertex = [f32; 5];
struct Input {
    normal: [f32; 3],
    vertices: [Vertex; 4],
}
#[allow(dead_code)]
struct Polygon {
    vertices: [Vertex; 4],
    normal: [f32; 3],
    cull_back: bool,
}
struct Mesh {
    parts: Vec<Vec<Polygon>>,
    polygons: usize,
    bytes: usize,
    allocator_bytes: usize,
}
// This Linux/glibc probe uses the system allocator; report the usable block size
// separately from the Vec's requested capacity and /proc process residency.
#[global_allocator]
static ALLOCATOR: std::alloc::System = std::alloc::System;
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
compile_error!("Run the standalone allocator probe on Linux/glibc");
unsafe extern "C" {
    fn malloc_usable_size(ptr: *mut std::ffi::c_void) -> usize;
}
fn mesh(faces: &[Input], pixels: &[u8]) -> Option<Mesh> {
    let mut m = Mesh {
        parts: Vec::new(),
        polygons: 0,
        bytes: 0,
        allocator_bytes: 0,
    };
    for part in faces.chunks(6) {
        let plans = part
            .iter()
            .map(|f| face::FacePlan::new(&f.vertices, f.normal, pixels, 1.))
            .collect::<Option<Vec<_>>>()?;
        let count = plans.iter().map(face::FacePlan::polygon_count).sum();
        let mut output = Vec::with_capacity(count);
        for plan in plans {
            plan.emit(|normal, vertices| {
                output.push(Polygon {
                    normal,
                    vertices,
                    cull_back: false,
                })
            });
        }
        assert_eq!(count, output.len());
        m.polygons += count;
        m.bytes += output.capacity() * size_of::<Polygon>();
        if output.capacity() > 0 {
            // The nonempty Vec owns this live, normally aligned System allocation.
            m.allocator_bytes += unsafe { malloc_usable_size(output.as_mut_ptr().cast()) };
        }
        m.parts.push(output);
    }
    Some(m)
}
fn rss(field: &str) -> usize {
    fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find_map(|s| s.strip_prefix(field))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let faces: Vec<_> = fs::read_to_string(&args[1])
        .unwrap()
        .lines()
        .map(|line| {
            let f: Vec<f32> = line
                .split_whitespace()
                .map(|s| s.parse().unwrap())
                .collect();
            Input {
                normal: f[..3].try_into().unwrap(),
                vertices: std::array::from_fn(|i| f[3 + i * 5..8 + i * 5].try_into().unwrap()),
            }
        })
        .collect();
    assert_eq!(faces.len(), 72);
    let n: usize = args[2].parse().unwrap();
    let mut pixels = vec![0; 256 * 256 * 4];
    for y in 0..256 {
        for x in 0..256 {
            pixels[(256 * y + x) * 4 + 3] = if (x + y) % 2 == 0 { 255 } else { 0 };
        }
    }
    let mut cache = geometry::LiveModels::default();
    let mut players = vec![None; n];
    let keys = (0..n).map(|i| format!("skin-{i}")).collect::<Vec<_>>();
    let mut builds = 0;
    let mut ns = 0;
    let mut polygons = 0;
    let mut allocated = 0;
    let start_rss = rss("VmRSS:");
    for _ in 0..3 {
        for i in 0..n {
            let slim = i % 2 == 1;
            let start = if slim { 36 } else { 0 };
            players[i] = cache.get_or_build(
                (1, 0),
                (&keys[i], "player", slim),
                || {
                    let t = Instant::now();
                    let m = mesh(&faces[start..start + 36], &pixels).unwrap();
                    ns += t.elapsed().as_nanos();
                    builds += 1;
                    polygons += m.polygons;
                    allocated += m.bytes;
                    Some(Arc::new(m))
                },
                |m| m.bytes,
            );
        }
    }
    let live_bytes: usize = players.iter().flatten().map(|m| m.bytes).sum();
    let resident = rss("VmRSS:");
    let stats = cache.snapshot();
    let hits = stats.hits;
    let actual: usize = players.iter().flatten().map(|m| m.allocator_bytes).sum();
    assert_eq!(
        (
            stats.active,
            stats.polygon_capacity_bytes,
            stats.builds,
            stats.hits
        ),
        (n, live_bytes, n as u64, 2 * n as u64)
    );
    let old = Arc::downgrade(players[0].as_ref().unwrap());
    for i in 0..20 {
        let id = format!("swap-{i}");
        players[0] = cache.get_or_build(
            (1, 0),
            (&id, "player", false),
            || mesh(&faces[..36], &pixels).map(Arc::new),
            |m| m.bytes,
        );
    }
    assert!(old.upgrade().is_none());
    let before_reload = Arc::downgrade(players[0].as_ref().unwrap());
    players[0] = cache.get_or_build(
        (1, 1),
        ("swap-19", "player", false),
        || mesh(&faces[..36], &pixels).map(Arc::new),
        |m| m.bytes,
    );
    assert!(before_reload.upgrade().is_none());
    assert!(
        cache
            .get_or_build(
                (1, 1),
                ("bad", "player", false),
                || mesh(&faces[..36], &pixels[..30]).map(Arc::new),
                |m| m.bytes
            )
            .is_none()
    );
    let weak = players
        .iter()
        .flatten()
        .map(Arc::downgrade)
        .collect::<Vec<_>>();
    drop(players);
    assert!(weak.iter().all(|w| w.upgrade().is_none()));
    let after = cache.snapshot();
    assert_eq!(
        (
            after.active,
            after.polygon_capacity_bytes,
            after.failed_builds,
            after.generation_changes
        ),
        (0, 0, 1, 1)
    );
    assert_eq!(after.collected, after.builds);
    println!(
        "{n},{builds},{hits},{},{polygons},{allocated},{ns},{live_bytes},{actual},{},{},{},{},{start_rss},{resident},{},{}",
        stats.collected,
        after.active,
        after.polygon_capacity_bytes,
        after.collected,
        after.builds,
        rss("VmRSS:"),
        rss("VmHWM:")
    );
}

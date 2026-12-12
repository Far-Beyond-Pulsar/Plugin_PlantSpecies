//! Small vector math, a deterministic random source and the mesh builders the growth models use.

use helio_clade_format::source::{Affine, SourceMesh, SourceVertex};

pub type V3 = [f32; 3];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}
pub fn norm(a: V3) -> V3 {
    let l = len(a);
    if l > 1e-12 {
        scale(a, 1.0 / l)
    } else {
        [0.0, 1.0, 0.0]
    }
}
pub fn lerp(a: V3, b: V3, t: f32) -> V3 {
    add(a, scale(sub(b, a), t))
}

/// A unit vector perpendicular to `d`, stable for nearly equal `d`.
pub fn perpendicular(d: V3) -> V3 {
    let r = if d[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
    norm(cross(d, r))
}

/// `v` rotated about the unit `axis` by `angle` radians (Rodrigues).
pub fn rotate(v: V3, axis: V3, angle: f32) -> V3 {
    let (s, c) = angle.sin_cos();
    add(add(scale(v, c), scale(cross(axis, v), s)), scale(axis, dot(axis, v) * (1.0 - c)))
}

/// A frame whose local +y is `dir`, rolled by `roll` about it, scaled by `s`, at `origin`.
pub fn frame(origin: V3, dir: V3, roll: f32, s: f32) -> Affine {
    let y = norm(dir);
    let x = rotate(perpendicular(y), y, roll);
    let z = cross(x, y);
    [[x[0] * s, y[0] * s, z[0] * s, origin[0]], [x[1] * s, y[1] * s, z[1] * s, origin[1]], [x[2] * s, y[2] * s, z[2] * s, origin[2]]]
}

/// SplitMix64: the same seed gives the same plant on every machine.
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0x9e37_79b9_7f4a_7c15)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// Uniform in 0..1.
    pub fn f(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    /// Uniform in `a..b`.
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    /// `v` varied by up to `share` either way.
    pub fn vary(&mut self, v: f32, share: f32) -> f32 {
        v * (1.0 + self.range(-share, share))
    }
}

/// A ring of tube vertices (see [`MeshBuilder::ring`]).
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub base: u32,
    pub centre: V3,
    pub radius: f32,
    pub sides: u32,
    pub x: V3,
    pub v: f32,
}

/// Builds one [`SourceMesh`].
#[derive(Default)]
pub struct MeshBuilder {
    pub mesh: SourceMesh,
}

impl MeshBuilder {
    pub fn vertex(&mut self, p: V3, n: V3, uv: [f32; 2]) -> u32 {
        self.mesh.vertices.push(SourceVertex { position: p, normal: n, uv });
        self.mesh.vertices.len() as u32 - 1
    }
    pub fn tri(&mut self, a: u32, b: u32, c: u32, material: u32) {
        self.mesh.triangles.push([a, b, c]);
        self.mesh.triangle_material.push(material);
    }

    /// A ring of `sides` vertices (plus the uv seam's repeat) about `c` with radius `r`, in the plane
    /// across `d`; its reference direction is `side` made perpendicular to `d`, so consecutive rings
    /// built from the previous ring's `x` line up. `v` is the bark's v here (it runs along the length,
    /// one unit a circumference).
    pub fn ring(&mut self, c: V3, r: f32, d: V3, side: V3, sides: u32, v: f32) -> Ring {
        let x = norm(sub(side, scale(d, dot(side, d))));
        let x = if len(x) < 0.5 { perpendicular(d) } else { x };
        let z = cross(d, x);
        let base = self.mesh.vertices.len() as u32;
        for k in 0..=sides {
            let t = k as f32 / sides as f32;
            let ang = t * std::f32::consts::TAU;
            let n = add(scale(x, ang.cos()), scale(z, ang.sin()));
            self.vertex(add(c, scale(n, r)), n, [t, v]);
        }
        Ring { base, centre: c, radius: r, sides, x, v }
    }

    /// The side of a tube between two rings of the same side count (no caps).
    pub fn join(&mut self, a: &Ring, b: &Ring, material: u32) {
        debug_assert_eq!(a.sides, b.sides);
        for k in 0..a.sides {
            let (a0, a1, b0, b1) = (a.base + k, a.base + k + 1, b.base + k, b.base + k + 1);
            self.tri(a0, a1, b0, material);
            self.tri(b0, a1, b1, material);
        }
    }

    /// A tube segment from `from` (a ring already built: the previous segment's end, so the two
    /// share it and the tube is one connected surface) to the point `b` with radius `rb`.
    pub fn extend(&mut self, from: &Ring, b: V3, rb: f32, material: u32) -> Ring {
        let d = norm(sub(b, from.centre));
        let circumference = (std::f32::consts::TAU * from.radius.max(rb)).max(1e-4);
        let v = from.v + len(sub(b, from.centre)) / circumference;
        let end = self.ring(b, rb, d, from.x, from.sides, v);
        self.join(from, &end, material);
        end
    }
    /// A flat leaf along +y from the origin: `outline(t)` is the half-width at `t` of the length,
    /// `segments` sections, folded about the midrib by `fold` radians (the edges rise toward +z).
    pub fn leaf(&mut self, length: f32, outline: &dyn Fn(f32) -> f32, segments: u32, fold: f32, material: u32) {
        let base = self.mesh.vertices.len() as u32;
        let (fs, fc) = fold.sin_cos();
        for s in 0..=segments {
            let t = s as f32 / segments as f32;
            let y = t * length;
            let w = outline(t) * length;
            // Left edge, midrib, right edge.
            for (side, u) in [(-1.0f32, 0.0f32), (0.0, 0.5), (1.0, 1.0)] {
                let p = [side * w * fc, y, w * fs * side.abs()];
                let n = if side == 0.0 { [0.0, 0.0, 1.0] } else { norm([-side * fs, 0.0, fc]) };
                self.vertex(p, n, [u, t]);
            }
        }
        for s in 0..segments {
            let r0 = base + 3 * s;
            let r1 = r0 + 3;
            for k in 0..2 {
                self.tri(r0 + k, r0 + k + 1, r1 + k, material);
                self.tri(r0 + k + 1, r1 + k + 1, r1 + k, material);
            }
        }
    }

    /// A needle: one flat tapering blade (two triangles) along +y of `length` and `width`, in the
    /// xy plane. A pine or spruce needle is a thin solid much flatter than long; as one blade it
    /// covers the same from every side as its simplified and thinned forms do (crossed blades
    /// lost one blade when simplified, which changed what they cover by direction).
    pub fn needle(&mut self, length: f32, width: f32, material: u32) {
        let h = width * 0.5;
        let n = [0.0, 0.0, 1.0];
        let b = self.mesh.vertices.len() as u32;
        self.vertex([-h, 0.0, 0.0], n, [0.0, 0.0]);
        self.vertex([h, 0.0, 0.0], n, [1.0, 0.0]);
        self.vertex([h * 0.3, length, 0.0], n, [1.0, 1.0]);
        self.vertex([-h * 0.3, length, 0.0], n, [0.0, 1.0]);
        self.tri(b, b + 1, b + 2, material);
        self.tri(b, b + 2, b + 3, material);
    }

    /// A small closed blob (an octahedron) of radius `r` at `c`: a flower bud or bell.
    pub fn blob(&mut self, c: V3, r: f32, material: u32) {
        let dirs: [V3; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
        let faces = [[0, 2, 4], [4, 2, 1], [1, 2, 5], [5, 2, 0], [4, 3, 0], [1, 3, 4], [5, 3, 1], [0, 3, 5]];
        for f in faces {
            let n = norm(add(add(dirs[f[0]], dirs[f[1]]), dirs[f[2]]));
            let b = self.mesh.vertices.len() as u32;
            for &i in &f {
                self.vertex(add(c, scale(dirs[i], r)), n, [0.5, 0.5]);
            }
            self.tri(b, b + 1, b + 2, material);
        }
    }
}

/// Area of a mesh's triangles of `material` (one side).
pub fn area(mesh: &SourceMesh, material: u32) -> f32 {
    mesh.triangles
        .iter()
        .zip(&mesh.triangle_material)
        .filter(|(_, &m)| m == material)
        .map(|(t, _)| {
            let [a, b, c] = t.map(|i| mesh.vertices[i as usize].position);
            0.5 * len(cross(sub(b, a), sub(c, a)))
        })
        .sum()
}

/// `m` applied to a point.
pub fn apply(m: &Affine, p: V3) -> V3 {
    std::array::from_fn(|r| m[r][0] * p[0] + m[r][1] * p[1] + m[r][2] * p[2] + m[r][3])
}

/// The largest column length of `m` (its largest scale).
pub fn max_scale(m: &Affine) -> f32 {
    (0..3).map(|c| (m[0][c] * m[0][c] + m[1][c] * m[1][c] + m[2][c] * m[2][c]).sqrt()).fold(0.0, f32::max)
}

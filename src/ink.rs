//! The world drawn as a parchment survey map, and the fog of blank paper
//! that ink spreads across as the traveller explores. After the Frontier
//! Survey Parchment mockup (`docs/mockups/parchment.html`).
//!
//! The map is drawn chunk by chunk. For each 64×64-cell chunk the CPU works
//! out how far every cell is from the coast (a signed distance, land
//! positive) and uploads it with a cell of apron as a small texture. A
//! fragment shader reads it with bilinear filtering, so the coast comes out
//! as a smooth line with a hand-drawn wobble; it then prints the sea's
//! sepia wash and four fading shore lines, all on noise-made parchment.
//! Hills, trees, dunes, waves and rivers are then drawn over it with the pen.
//!
//! The fog works the same way: a texture holds, for each cell on screen,
//! how far inside the explored area it is, eased while ink is still
//! spreading. The fog shader covers what is outside with the same
//! parchment, stains a brown halo just outside the front and pools dark ink
//! just inside it. Shaders are GLSL ES 1.00 on Gizlet OS and GLSL 3.30 on
//! desktops; without them (or with `WORLDTRIP_CPU_FOG=1`) both are drawn
//! cell by cell on the CPU.

use crate::art::{self, pal};
use crate::data;
use crate::gfx::{self, fade, mix};
use crate::world::fog::Fog;
use crate::world::map::{self, Map, CELL_PX, CHUNK};
use raylib_sys::{self as ffi, Rectangle, Shader, Texture2D};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::OnceLock;

// ---- The spreading animation --------------------------------------------

/// Cells revealed recently, and how long ago the ink reached each.
#[derive(Default)]
pub struct Spread {
    /// Seconds since the ink front reached each cell; negative while on its way.
    cells: HashMap<(i32, i32), f32>,
    /// Time within one blot cycle; stays precise even on long journeys.
    phase: f32,
}

impl Spread {
    /// Seconds a cell is tracked after the front reaches it.
    pub const DURATION: f32 = 0.8;
    /// How fast the ink soaks inward past the front, in cells per second.
    const SOAK: f32 = 4.0;

    const PERIOD: f32 = 1.0;
    const PITCH: i32 = 4; // cells, not terrain chunks
    const WICK: f32 = 4.5; // cells per second

    /// A jittered ink source per patch of paper. Each source releases drops at
    /// its own phase. Cells discovered on different frames before the same
    /// drop open on *one* expanding circle, not on successive player fronts.
    /// Use the first drop to arrive from any neighbour: circles flow across
    /// patch boundaries instead of exposing rectangles or Voronoi edges.
    fn delay(&self, x: i32, y: i32) -> f32 {
        let p = Self::PITCH;
        let (bx, by) = (x.div_euclid(p), y.div_euclid(p));
        let mut first = f32::INFINITY;
        // The home source is within 4.25 cells and waits at most one period.
        // A source beyond this neighbourhood is >=9 cells away: it can't win.
        for j in by - 2..=by + 2 {
            for i in bx - 2..=bx + 2 {
                let k = i.rem_euclid(map::W / p); // wrap identity, not the local distance
                                                  // Source positions lie in [1, 3] of the four-cell patch;
                                                  // subtract the sampled cell centre, not its top-left edge.
                let dx = (i * p - x) as f32 + 0.5 + 2.0 * art::hash(k, j, 91);
                let dy = (j * p - y) as f32 + 0.5 + 2.0 * art::hash(k, j, 92);
                let wait = (art::hash(k, j, 93) * Self::PERIOD - self.phase).rem_euclid(Self::PERIOD);
                first = first.min(wait + dx.hypot(dy) / Self::WICK);
            }
        }
        first
    }

    pub fn add(&mut self, cells: &[(i32, i32)]) {
        for &(x, y) in cells {
            let delay = self.delay(x, y);
            self.cells.insert((x.rem_euclid(map::W), y), -delay);
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.phase = (self.phase + dt).rem_euclid(Self::PERIOD);
        for a in self.cells.values_mut() {
            *a += dt;
        }
        self.cells.retain(|_, a| *a < Spread::DURATION);
    }

    #[cfg(test)]
    pub fn active(&self) -> bool {
        !self.cells.is_empty()
    }

    /// How much paper still covers a cell: 1 unexplored, 0 clear.
    #[cfg(test)]
    pub fn cover(&self, fog: &Fog, x: i32, y: i32) -> f32 {
        if !fog.get(x, y) {
            return 1.0;
        }
        match self.cells.get(&(x.rem_euclid(map::W), y)) {
            Some(&a) => 1.0 - gfx::ease_out(a.max(0.0) / Spread::DURATION),
            None => 0.0,
        }
    }

    /// How deep inside the explored area a cell is, in cells, given its
    /// settled depth `d`: while ink is still soaking in, it is shallower.
    fn depth(&self, x: i32, y: i32, d: f32) -> f32 {
        match self.cells.get(&(x.rem_euclid(map::W), y)) {
            Some(&a) => d.min(a * Spread::SOAK),
            None => d,
        }
    }
}

// ---- The camera ----------------------------------------------------------

/// Where the world camera looks, in cells: the canvas centre.
#[derive(Clone, Copy)]
pub struct Cam {
    pub x: f32,
    pub y: f32,
}

impl Cam {
    /// A point in cells on the canvas.
    pub fn screen(&self, x: f32, y: f32) -> (f32, f32) {
        (gfx::W / 2.0 + map::dx(self.x, x) * CELL_PX, gfx::H / 2.0 + (y - self.y) * CELL_PX)
    }

    /// The cells the canvas shows, with a margin of `m`: `(x0, y0, w, h)`.
    pub fn window(&self, m: i32) -> (i32, i32, i32, i32) {
        let half_w = gfx::W / CELL_PX / 2.0;
        let half_h = gfx::H / CELL_PX / 2.0;
        let x0 = (self.x - half_w).floor() as i32 - m;
        let y0 = (self.y - half_h).floor() as i32 - m;
        (x0, y0, (half_w * 2.0) as i32 + 2 + 2 * m, (half_h * 2.0) as i32 + 2 + 2 * m)
    }
}

// ---- Distance to the coast -------------------------------------------------------

/// Distances are searched this many cells out, and capped there.
const REACH: i32 = 4;
/// Cells of apron around a chunk's texture, so filtering meets its neighbours.
const APRON: i32 = 2; // cubic sampling reads two texels past the chunk
const SIDE: i32 = CHUNK + 2 * APRON;

/// Offsets within `r` cells, nearest first.
fn offsets(r: i32) -> &'static [(i32, i32, f32)] {
    static O3: OnceLock<Vec<(i32, i32, f32)>> = OnceLock::new();
    static O4: OnceLock<Vec<(i32, i32, f32)>> = OnceLock::new();
    let make = move || {
        let mut v: Vec<(i32, i32, f32)> = (-r..=r)
            .flat_map(|y| (-r..=r).map(move |x| (x, y, ((x * x + y * y) as f32).sqrt())))
            .filter(|o| o.2 > 0.0 && o.2 <= r as f32 + 0.5)
            .collect();
        v.sort_by(|a, b| a.2.total_cmp(&b.2));
        v
    };
    if r == 3 {
        O3.get_or_init(make)
    } else {
        O4.get_or_init(make)
    }
}

/// A chunk's cells with an apron: signed distance to the coast (land
/// positive), and which are desert, ice and forest.
pub struct Coast {
    pub d: Vec<f32>,
    kind: Vec<u8>,
}

struct Cpu {
    /// The map the cache was made from; another map empties it.
    map: u32,
    coasts: HashMap<i32, Rc<Coast>>,
    order: VecDeque<i32>,
}

thread_local! {
    static CPU: RefCell<Cpu> = RefCell::new(Cpu { map: 0, coasts: HashMap::new(), order: VecDeque::new() });
}

fn chunk_key(cx: i32, cy: i32) -> i32 {
    cy * (map::W / CHUNK) + cx.rem_euclid(map::W / CHUNK)
}

/// The coast distances of a chunk, worked out once and kept a while.
pub fn coast(map: &Map, cx: i32, cy: i32) -> Rc<Coast> {
    let key = chunk_key(cx, cy);
    CPU.with(|c| {
        let mut c = c.borrow_mut();
        if c.map != map.id {
            c.map = map.id;
            c.coasts.clear();
            c.order.clear();
        }
    });
    if let Some(c) = CPU.with(|c| c.borrow().coasts.get(&key).cloned()) {
        return c;
    }
    let d = data::get();
    let m = APRON + REACH;
    let pw = CHUNK + 2 * m;
    let (x0, y0) = (cx * CHUNK - m, cy * CHUNK - m);
    let terr: Vec<u8> = (0..pw * pw).map(|i| map.at(x0 + i % pw, y0 + i / pw)).collect();
    let land: Vec<bool> = terr.iter().map(|&g| d.terrain(g).speed > 0.0).collect();
    let mut dist = Vec::with_capacity((SIDE * SIDE) as usize);
    let mut kind = Vec::with_capacity((SIDE * SIDE) as usize);
    for j in 0..SIDE {
        for i in 0..SIDE {
            let (px, py) = (i + REACH, j + REACH);
            let me = land[(py * pw + px) as usize];
            let near = offsets(REACH)
                .iter()
                .find(|(ox, oy, _)| land[((py + oy) * pw + px + ox) as usize] != me)
                .map_or(REACH as f32, |o| o.2 - 0.5);
            dist.push(if me { near } else { -near });
            kind.push(match d.terrain(terr[(py * pw + px) as usize]).key {
                "desert" => 1,
                "ice" => 2,
                "forest" => 3,
                _ => 0,
            });
        }
    }
    let c = Rc::new(Coast { d: dist, kind });
    CPU.with(|cpu| {
        let mut cpu = cpu.borrow_mut();
        if cpu.order.len() >= 96 {
            if let Some(old) = cpu.order.pop_front() {
                cpu.coasts.remove(&old);
            }
        }
        cpu.coasts.insert(key, c.clone());
        cpu.order.push_back(key);
    });
    c
}

/// The coast distance at a point in cells, smoothly between cell centres.
pub fn coast_at(map: &Map, x: f32, y: f32) -> f32 {
    let (gx, gy) = (x - 0.5, y - 0.5);
    let (ix, iy) = (gx.floor() as i32, gy.floor() as i32);
    if !(0..map::H - 1).contains(&iy) {
        return -(REACH as f32);
    }
    let (cx, cy) = (ix.div_euclid(CHUNK), iy.div_euclid(CHUNK));
    let c = coast(map, cx, cy);
    let (lx, ly) = (ix - cx * CHUNK + APRON, iy - cy * CHUNK + APRON);
    let at = |i: i32, j: i32| c.d[(j * SIDE + i) as usize];
    let (fx, fy) = (gx - ix as f32, gy - iy as f32);
    let top = at(lx, ly) + (at(lx + 1, ly) - at(lx, ly)) * fx;
    let bot = at(lx, ly + 1) + (at(lx + 1, ly + 1) - at(lx, ly + 1)) * fx;
    top + (bot - top) * fy
}

/// The coast distance at a cell's centre.
fn coast_cell(map: &Map, x: i32, y: i32) -> f32 {
    if !(0..map::H).contains(&y) {
        return -(REACH as f32);
    }
    let (cx, cy) = (x.div_euclid(CHUNK), y.div_euclid(CHUNK));
    let c = coast(map, cx, cy);
    c.d[((y - cy * CHUNK + APRON) * SIDE + x - cx * CHUNK + APRON) as usize]
}

// ---- Shaders ---------------------------------------------------------------------

const PRELUDE: &str = r#"
uniform sampler2D texture0;
uniform vec2 origin;
uniform vec2 size;
IN vec2 fragTexCoord;
IN vec4 fragColor;

// Lattice noise kept periodic over 256 lattice steps; every frequency used
// divides 1024 cells, so the sheet holds still while `origin` wraps.
float hash(vec2 p) {
    p = mod(p, 256.0);
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}
float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
float fbm(vec2 p) {
    float t = 0.0;
    float a = 0.5;
    float n = 0.0;
    for (int i = 0; i < 4; i++) {
        t += a * vnoise(p);
        n += a;
        p *= 2.0;
        a *= 0.5;
    }
    return t / n;
}
// A cubic B-spline read of texture0 (four bilinear taps). Distance fields
// read this way give round coasts instead of the cell lattice's corners.
vec4 cubicw(float v) {
    vec4 n = vec4(1.0, 2.0, 3.0, 4.0) - v;
    vec4 s = n * n * n;
    float x = s.x;
    float y = s.y - 4.0 * s.x;
    float z = s.z - 4.0 * s.y + 6.0 * s.x;
    return vec4(x, y, z, 6.0 - x - y - z) * (1.0 / 6.0);
}
vec4 bicubic(vec2 uv) {
    vec2 p = uv * size - 0.5;
    vec2 f = fract(p);
    p -= f;
    vec4 xc = cubicw(f.x);
    vec4 yc = cubicw(f.y);
    vec4 c = vec4(p.x - 0.5, p.x + 1.5, p.y - 0.5, p.y + 1.5);
    vec4 s = vec4(xc.x + xc.y, xc.z + xc.w, yc.x + yc.y, yc.z + yc.w);
    vec4 o = (c + vec4(xc.y, xc.w, yc.y, yc.w) / s) / vec4(size.x, size.x, size.y, size.y);
    vec4 s0 = TEX(texture0, o.xz);
    vec4 s1 = TEX(texture0, o.yz);
    vec4 s2 = TEX(texture0, o.xw);
    vec4 s3 = TEX(texture0, o.yw);
    float sx = s.x / (s.x + s.y);
    float sy = s.z / (s.z + s.w);
    return mix(mix(s3, s2, sx), mix(s1, s0, sx), sy);
}
// Old parchment: stains, a yellowed tint, fibres and grain.
vec3 parchment(vec2 cell) {
    float blot = fbm(cell * 0.25);
    float tint = fbm(cell * 0.5 + vec2(17.0, 5.0));
    float fib = vnoise(vec2(cell.x * 8.0, cell.y * 0.5)) - 0.5;
    float grain = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5;
    float k = 1.0 - 0.26 * (blot - 0.5) - 0.05 * (fib + grain * 0.6);
    float t = clamp((tint - 0.45) * 2.0, 0.0, 1.0);
    return mix(vec3(0.918, 0.847, 0.682), vec3(0.847, 0.741, 0.533), t) * k;
}
"#;

const MAP_FS: &str = r#"
void main() {
    vec4 t = TEX(texture0, fragTexCoord);
    vec2 cell = origin + fragTexCoord * size;
    // Distance to the coast in cells, land positive, with a hand's wobble.
    float d = (bicubic(fragTexCoord).r * 255.0 - 128.0) / 40.0;
    d += (fbm(cell * 0.5 + vec2(3.0, 9.0)) - 0.5) * 0.45 + (vnoise(cell * 4.0) - 0.5) * 0.07;
    vec3 col = parchment(cell);
    col *= mix(vec3(1.0), vec3(1.03, 0.97, 0.86), t.g * 0.6);
    col = mix(col, vec3(0.95, 0.93, 0.87), t.b * 0.5);
    col *= mix(vec3(1.0), vec3(0.94, 0.95, 0.86), t.a * 0.5);
    float land = smoothstep(-0.03, 0.03, d);
    col = mix(mix(col, vec3(0.722, 0.612, 0.416), 0.42), col, land);
    col *= 1.0 - land * 0.09 * (1.0 - smoothstep(0.0, 0.55, d));
    vec3 ink = vec3(0.227, 0.153, 0.086);
    float coast = 1.0 - smoothstep(0.045, 0.08, abs(d));
    float s = 0.60 * (1.0 - smoothstep(0.022, 0.045, abs(d + 0.22)));
    s = max(s, 0.44 * (1.0 - smoothstep(0.018, 0.04, abs(d + 0.47))));
    s = max(s, 0.27 * (1.0 - smoothstep(0.018, 0.04, abs(d + 0.78))));
    s = max(s, 0.16 * (1.0 - smoothstep(0.018, 0.04, abs(d + 1.19))));
    col = mix(col, ink, max(coast, s * (1.0 - land)));
    OUT = vec4(col, 1.0) * fragColor;
}
"#;

const FOG_FS: &str = r#"
void main() {
    // How deep inside the explored area, in cells (outside negative).
    float d = (bicubic(fragTexCoord).r * 255.0 - 128.0) / 40.0;
    vec2 cell = origin + fragTexCoord * size;
    float s = d + (fbm(cell * 0.5 + vec2(11.0, 2.0)) - 0.5) * 1.3 + (vnoise(cell * 3.0) - 0.5) * 0.22;
    float T = vnoise(cell * 4.0 + vec2(5.0, 7.0));
    vec3 col = parchment(cell);
    float covered = 1.0 - smoothstep(-0.04, 0.04, s);
    // A brown stain bleeding just outside the front...
    col = mix(col, vec3(0.620, 0.482, 0.271), 0.22 * clamp(1.0 + s, 0.0, 1.0) * (0.4 + T * 1.2));
    // ...and ink pooled just inside it.
    float r = clamp(s / 0.5, 0.0, 1.0);
    float rim = 0.55 * (1.0 - r) * (1.0 - r) * (0.5 + T) * (1.0 - covered);
    OUT = vec4(mix(vec3(0.227, 0.141, 0.071), col, covered), max(covered, rim)) * fragColor;
}
"#;

fn source(body: &str) -> String {
    let head = if cfg!(feature = "gizlet-os") {
        "#version 100\n#ifdef GL_FRAGMENT_PRECISION_HIGH\nprecision highp float;\n#else\nprecision mediump float;\n#endif\n#define IN varying\n#define TEX texture2D\n#define OUT gl_FragColor\n"
    } else {
        "#version 330\n#define IN in\n#define TEX texture\nout vec4 finalColor;\n#define OUT finalColor\n"
    };
    format!("{head}{PRELUDE}{body}")
}

pub fn map_shader_source() -> String {
    source(MAP_FS)
}

pub fn fog_shader_source() -> String {
    source(FOG_FS)
}

/// Sets the shader's `origin` and `size`, flushing what was drawn with the old ones.
fn set_view(shader: Shader, origin: (i32, i32), size: (f32, f32)) {
    unsafe {
        ffi::rlDrawRenderBatchActive();
        let set = |name: &std::ffi::CStr, v: [f32; 2]| {
            let loc = ffi::GetShaderLocation(shader, name.as_ptr());
            ffi::SetShaderValue(shader, loc, v.as_ptr().cast(), ffi::ShaderUniformDataType::SHADER_UNIFORM_VEC2 as i32);
        };
        set(c"origin", [origin.0.rem_euclid(1024) as f32, origin.1.rem_euclid(1024) as f32]);
        set(c"size", [size.0, size.1]);
    }
}

// ---- GPU state -------------------------------------------------------------

struct Gpu {
    map: u32,
    chunks: HashMap<i32, (Texture2D, u64)>,
    frame: u64,
    fog: Option<(Texture2D, i32, i32)>,
    pixels: Vec<u8>,
}

thread_local! {
    static GPU: RefCell<Gpu> = RefCell::new(Gpu { map: 0, chunks: HashMap::new(), frame: 0, fog: None, pixels: Vec::new() });
}

/// Chunk textures kept on the GPU; a screen shows at most four.
const KEEP: usize = 16;

/// A chunk's texture. For the shader: distance in red, desert, ice and
/// forest in green, blue and alpha. Without it: the colors themselves.
fn chunk_texture(gpu: &mut Gpu, map: &Map, cx: i32, cy: i32, shaded: bool) -> Option<Texture2D> {
    if !(0..map::H / CHUNK).contains(&cy) {
        return None;
    }
    if gpu.map != map.id {
        gpu.map = map.id;
        for (_, (t, _)) in gpu.chunks.drain() {
            unsafe { ffi::UnloadTexture(t) };
        }
    }
    let key = chunk_key(cx, cy);
    let frame = gpu.frame;
    if let Some((t, used)) = gpu.chunks.get_mut(&key) {
        *used = frame;
        return Some(*t);
    }
    let c = coast(map, cx, cy);
    let mut px = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for (i, (&d, &k)) in c.d.iter().zip(&c.kind).enumerate() {
        if shaded {
            let flag = |n: u8| if k == n { 255 } else { 0 };
            px.extend_from_slice(&[(128.0 + d * 40.0).round().clamp(0.0, 255.0) as u8, flag(1), flag(2), flag(3)]);
        } else {
            let (x, y) = (cx * CHUNK - APRON + i as i32 % SIDE, cy * CHUNK - APRON + i as i32 / SIDE);
            let paper = mix(pal::PAPER, pal::PAPER_TINT, art::vnoise(x as f32 * 0.3, y as f32 * 0.3, 2) * 0.8);
            let g = map.at(x, y);
            let base = mix(paper, gfx::rgb(data::get().terrain(g).color), 0.2);
            let col = if d < 0.0 { mix(base, pal::SEA_TINT, 0.42) } else { base };
            px.extend_from_slice(&[col.r, col.g, col.b, 255]);
        }
    }
    let tex = art::upload(&mut px, SIDE, SIDE);
    unsafe { ffi::SetTextureWrap(tex, ffi::TextureWrap::TEXTURE_WRAP_CLAMP as i32) };
    if gpu.chunks.len() >= KEEP {
        if let Some((&old, _)) = gpu.chunks.iter().min_by_key(|(_, (_, used))| *used) {
            if let Some((t, _)) = gpu.chunks.remove(&old) {
                unsafe { ffi::UnloadTexture(t) };
            }
        }
    }
    gpu.chunks.insert(key, (tex, frame));
    Some(tex)
}

// ---- The map ---------------------------------------------------------------------

/// Draws the survey map under the camera, one chunk at a time.
pub fn draw_map(map: &Map, cam: Cam, shader: Option<Shader>) {
    let (x0, y0, w, h) = cam.window(0);
    GPU.with(|g| {
        let mut gpu = g.borrow_mut();
        gpu.frame += 1;
        if let Some(s) = shader {
            unsafe { ffi::BeginShaderMode(s) };
        }
        for cy in y0.div_euclid(CHUNK)..=(y0 + h).div_euclid(CHUNK) {
            for cx in x0.div_euclid(CHUNK)..=(x0 + w).div_euclid(CHUNK) {
                let (sx, sy) = cam.screen((cx * CHUNK) as f32, (cy * CHUNK) as f32);
                let size = CHUNK as f32 * CELL_PX;
                let Some(t) = chunk_texture(&mut gpu, map, cx, cy, shader.is_some()) else {
                    if shader.is_some() {
                        unsafe { ffi::EndShaderMode() };
                    }
                    gfx::rect(sx, sy, size, size, mix(pal::PAPER, pal::SEA_TINT, 0.42));
                    if let Some(s) = shader {
                        unsafe { ffi::BeginShaderMode(s) };
                    }
                    continue;
                };
                if let Some(s) = shader {
                    set_view(s, (cx * CHUNK - APRON, cy * CHUNK - APRON), (SIDE as f32, SIDE as f32));
                }
                let a = APRON as f32;
                gfx::tex(t, (a, a, CHUNK as f32, CHUNK as f32), (sx, sy, size, size), (0.0, 0.0), gfx::WHITE);
            }
        }
        if shader.is_some() {
            unsafe {
                ffi::rlDrawRenderBatchActive();
                ffi::EndShaderMode();
            }
        } else {
            cpu_coast(map, cam);
        }
    });
}

/// The coast as cell edges in ink, when there is no shader.
fn cpu_coast(map: &Map, cam: Cam) {
    let (x0, y0, w, h) = cam.window(1);
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            if coast_cell(map, x, y) < 0.0 {
                continue;
            }
            let (sx, sy) = cam.screen(x as f32, y as f32);
            let s = CELL_PX;
            for (dx, dy, ax, ay, bx, by) in
                [(0, -1, 0.0, 0.0, s, 0.0), (0, 1, 0.0, s, s, s), (-1, 0, 0.0, 0.0, 0.0, s), (1, 0, s, 0.0, s, s)]
            {
                if coast_cell(map, x + dx, y + dy) < 0.0 {
                    gfx::line(sx + ax, sy + ay, sx + bx, sy + by, 1.7, pal::INK);
                }
            }
        }
    }
}

/// A hachured hill, as in the mockup: an outline and five strokes of shade.
pub fn hill(x: f32, y: f32, s: f32, seed: i32) {
    let c = pal::SEPIA;
    gfx::curve((x - s, y), (x - s * 0.3, y - s * 1.05), (x, y - s * 0.95), 0.8, c);
    gfx::curve((x, y - s * 0.95), (x + s * 0.4, y - s * 0.9), (x + s, y), 0.8, c);
    for i in 0..5 {
        let k = 0.25 + i as f32 * 0.13 + art::hash(seed, i, 9) * 0.04;
        gfx::line(x + s * (k - 0.1), y - s * 0.85 * (1.0 - (k - 0.25) * 0.9), x + s * (k + 0.05), y - s * 0.1, 0.8, c);
    }
}

/// A pale-ink copse: a smaller tree behind a larger one, crowns with an
/// uneven edge, forked trunks drawn over them and a stroke of ground.
/// `u` scales it (1 is about 20 px wide); `flip` mirrors it.
pub fn tree(x: f32, y: f32, u: f32, flip: bool) {
    let f = if flip { -u } else { u };
    let p = |dx: f32, dy: f32| (x + dx * f, y + dy * u);
    let crown = |blobs: &[(f32, f32, f32)], c: ffi::Color| {
        for &(dx, dy, r) in blobs {
            let (cx, cy) = p(dx, dy);
            gfx::circle(cx, cy, r * u, c);
        }
    };
    let pen = |a: (f32, f32), b: (f32, f32), w: f32, c: ffi::Color| {
        let (a, b) = (p(a.0, a.1), p(b.0, b.1));
        gfx::line(a.0, a.1, b.0, b.1, w * u.max(0.8), c);
    };
    let (back, front) = (gfx::rgb(0xBEB997), gfx::rgb(0xA8A98A));
    let (rim, bark, ground) = (gfx::rgb(0x81785B), gfx::rgb(0x716448), fade(gfx::rgb(0xA8966F), 0.8));
    // The tree behind.
    crown(&[(-7.5, -5.0, 2.4), (-6.5, -7.6, 2.8), (-4.0, -8.8, 2.7), (-3.0, -6.0, 2.5)], back);
    pen((-5.2, 2.0), (-5.0, -6.0), 0.85, mix(bark, back, 0.35));
    pen((-5.1, -2.8), (-7.0, -5.0), 0.7, mix(bark, back, 0.35));
    // The tree in front, its upper left edge inked.
    let blobs = [(-0.2, -8.0, 2.8), (2.2, -11.0, 3.4), (6.0, -11.6, 3.0), (8.4, -7.6, 2.9), (3.4, -6.4, 3.2)];
    crown(&blobs, front);
    for &(dx, dy, r) in &blobs[..4] {
        let (cx, cy) = p(dx, dy);
        let (a0, a1) = if flip { (220.0, 340.0) } else { (200.0, 320.0) };
        gfx::ring(cx, cy, (r - 0.55) * u, r * u, a0, a1, rim);
    }
    pen((3.4, 1.6), (3.0, -9.0), 1.05, bark);
    pen((3.2, -4.6), (0.6, -7.6), 0.8, bark);
    pen((3.1, -6.0), (5.6, -8.8), 0.8, bark);
    pen((-9.0, 2.2), (-4.0, 2.0), 0.6, ground);
    pen((1.0, 2.8), (7.0, 2.2), 0.6, ground);
}

/// Pen marks over the map: hills, trees, dunes, ice, waves and rivers.
pub fn draw_marks(map: &Map, cam: Cam, t: f32) {
    let (x0, y0, w, h) = cam.window(1);
    let d = data::get();
    let (pw, ph) = (w + 2, h + 2);
    let patch: Vec<u8> =
        (0..ph).flat_map(|j| (0..pw).map(move |i| (i, j))).map(|(i, j)| map.at(x0 - 1 + i, y0 - 1 + j)).collect();
    let at = |x: i32, y: i32| patch[((y - y0 + 1) * pw + (x - x0 + 1)) as usize];
    let river_ink = fade(mix(pal::INK, pal::WATER, 0.5), 0.85);
    let wave = fade(pal::SEPIA, 0.44);
    // Rivers first, from cell to neighbouring cell, so marks sit on top.
    let centre = |x: i32, y: i32| {
        let (sx, sy) = cam.screen(x as f32 + 0.5, y as f32 + 0.5);
        (sx + (art::hash(x, y, 21) - 0.5) * 7.0, sy + (art::hash(x, y, 22) - 0.5) * 7.0)
    };
    // Each river cell bends a curve between the midpoints to its neighbours,
    // so neighbouring cells meet tangentially. A diagonal step that an
    // orthogonal neighbour already covers is skipped: no stair-step corners.
    let river = |x: i32, y: i32| at(x, y) == map::RIVER;
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            if !river(x, y) {
                continue;
            }
            let c = centre(x, y);
            let mut ends: Vec<(f32, f32)> = Vec::with_capacity(8);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                if !river(x + dx, y + dy) || (dx != 0 && dy != 0 && (river(x + dx, y) || river(x, y + dy))) {
                    continue;
                }
                let n = centre(x + dx, y + dy);
                ends.push(((c.0 + n.0) / 2.0, (c.1 + n.1) / 2.0));
            }
            match ends.len() {
                0 => gfx::circle(c.0, c.1, 0.9, river_ink),
                2 => {
                    // Pull the bend toward the chord: a staircase reads as one diagonal.
                    let (m0, m1) = (ends[0], ends[1]);
                    let k = ((c.0 + (m0.0 + m1.0) / 2.0) / 2.0, (c.1 + (m0.1 + m1.1) / 2.0) / 2.0);
                    gfx::curve(m0, k, m1, 1.5, river_ink);
                }
                _ => {
                    for m in &ends {
                        gfx::line(c.0, c.1, m.0, m.1, 1.5, river_ink);
                    }
                    gfx::circle(c.0, c.1, 0.75, river_ink);
                }
            }
            for m in &ends {
                gfx::circle(m.0, m.1, 0.75, river_ink);
            }
        }
    }
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let g = at(x, y);
            let (sx, sy) = cam.screen(x as f32, y as f32);
            let r = art::hash(x, y, 11);
            let (jx, jy) = (sx + 3.0 + art::hash(x, y, 12) * 10.0, sy + 4.0 + art::hash(x, y, 13) * 10.0);
            let key = d.terrain(g).key;
            // Hills gather where a slow noise runs high, away from the coast.
            let hilly = matches!(key, "grass" | "desert" | "coast")
                && art::fbm(x as f32 * 0.09, y as f32 * 0.09, 41, 3) > 0.6
                && coast_cell(map, x, y) > 1.4;
            match key {
                _ if hilly && r < 0.45 => hill(jx, jy + 4.0, 7.0 + art::hash(x, y, 14) * 5.0, x * 31 + y),
                "forest" => {
                    // Copses: several where a slow noise runs high, a few elsewhere,
                    // with paper left between them for paths and marks.
                    let grove = art::vnoise(x as f32 * 0.28, y as f32 * 0.28, 5);
                    if r < grove * 0.42 - 0.12 {
                        tree(jx, jy + 4.0, 0.62 + art::hash(x, y, 17) * 0.3, art::hash(x, y, 19) < 0.5);
                    }
                }
                "grass" if r < 0.12 => {
                    for k in -1..=1 {
                        let k = k as f32;
                        gfx::line(jx + k * 1.6, jy + 3.0, jx + k * 2.6, jy - 2.0 + k.abs(), 0.7, fade(pal::SEPIA, 0.7));
                    }
                }
                "desert" => {
                    for k in 0..3 {
                        let (dx, dy) = (art::hash(x, y, 30 + k) * 14.0 + 1.0, art::hash(x, y, 40 + k) * 14.0 + 1.0);
                        gfx::circle(sx + dx, sy + dy, 0.6, fade(pal::SEPIA, 0.6));
                    }
                    if r < 0.14 {
                        gfx::curve((jx - 6.0, jy + 2.0), (jx - 1.0, jy - 3.0), (jx + 6.0, jy + 2.0), 0.8, pal::SEPIA);
                        for k in 0..3 {
                            let hx = jx - 2.0 + k as f32 * 2.2;
                            gfx::line(hx, jy + 0.5, hx - 1.2, jy + 2.6, 0.5, fade(pal::SEPIA, 0.6));
                        }
                    }
                }
                "ice" if r < 0.3 => {
                    gfx::line(jx - 4.0, jy, jx + 3.0, jy - 1.0, 0.6, fade(pal::SEPIA, 0.45));
                    gfx::line(jx - 2.0, jy + 2.5, jx + 4.0, jy + 1.6, 0.6, fade(pal::SEPIA, 0.45));
                }
                "coast" if r < 0.25 => gfx::circle(jx, jy, 0.6, fade(pal::SEPIA, 0.55)),
                "ocean" | "lake" if r < 0.05 && coast_cell(map, x, y) < -2.2 => {
                    let k = (t * 1.2 + r * 60.0).sin() * 0.8;
                    gfx::curve((jx - 6.0, jy + k), (jx - 3.0, jy - 3.0 + k), (jx, jy + k), 0.7, wave);
                    gfx::curve((jx, jy + k), (jx + 3.0, jy + 3.0 + k), (jx + 6.0, jy + k), 0.7, wave);
                }
                _ => {}
            }
        }
    }
}

// ---- Fog -----------------------------------------------------------------------

/// Covers what the traveller has not seen with paper, ink spreading at its edge.
pub fn draw_fog(fog: &Fog, spread: &Spread, cam: Cam, shader: Option<Shader>) {
    let (x0, y0, w, h) = cam.window(2);
    // Which cells are explored, with room to search around them.
    let r = 3;
    let (bw, bh) = (w + 2 * r, h + 2 * r);
    let seen: Vec<bool> =
        (0..bh).flat_map(|j| (0..bw).map(move |i| (i, j))).map(|(i, j)| fog.get(x0 - r + i, y0 - r + j)).collect();
    GPU.with(|g| {
        let mut gpu = g.borrow_mut();
        let gpu = &mut *gpu;
        gpu.pixels.clear();
        for j in 0..h {
            for i in 0..w {
                let me = seen[((j + r) * bw + i + r) as usize];
                let near = offsets(r)
                    .iter()
                    .find(|(ox, oy, _)| seen[((j + r + oy) * bw + i + r + ox) as usize] != me)
                    .map_or(r as f32, |o| o.2 - 0.5);
                let d = if me { spread.depth(x0 + i, y0 + j, near) } else { -near };
                gpu.pixels.push((128.0 + d * 40.0).round().clamp(0.0, 255.0) as u8);
            }
        }
        let Some(shader) = shader else {
            cpu_fog(&gpu.pixels, x0, y0, w, h, cam);
            return;
        };
        if gpu.fog.is_none_or(|(_, fw, fh)| (fw, fh) != (w, h)) {
            if let Some((t, _, _)) = gpu.fog.take() {
                unsafe { ffi::UnloadTexture(t) };
            }
            unsafe {
                let mut img = ffi::GenImageColor(w, h, gfx::WHITE);
                ffi::ImageFormat(&mut img, ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_GRAYSCALE as i32);
                let t = ffi::LoadTextureFromImage(img);
                ffi::UnloadImage(img);
                ffi::SetTextureFilter(t, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
                ffi::SetTextureWrap(t, ffi::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
                gpu.fog = Some((t, w, h));
            }
        }
        let (tex, _, _) = gpu.fog.expect("made above");
        let (sx, sy) = cam.screen(x0 as f32, y0 as f32);
        unsafe {
            ffi::UpdateTexture(tex, gpu.pixels.as_ptr().cast());
            ffi::BeginShaderMode(shader);
            set_view(shader, (x0, y0), (w as f32, h as f32));
            ffi::DrawTexturePro(
                tex,
                Rectangle { x: 0.0, y: 0.0, width: w as f32, height: h as f32 },
                Rectangle { x: sx, y: sy, width: w as f32 * CELL_PX, height: h as f32 * CELL_PX },
                gfx::v(0.0, 0.0),
                0.0,
                gfx::WHITE,
            );
            ffi::rlDrawRenderBatchActive();
            ffi::EndShaderMode();
        }
    });
}

/// The fog without a shader: paper over unexplored cells, a stain outside
/// the front and ink inside it.
fn cpu_fog(depth: &[u8], x0: i32, y0: i32, w: i32, h: i32, cam: Cam) {
    let s = CELL_PX;
    for j in 0..h {
        for i in 0..w {
            let d = (depth[(j * w + i) as usize] as f32 - 128.0) / 40.0;
            let (sx, sy) = cam.screen((x0 + i) as f32, (y0 + j) as f32);
            if d < 0.0 {
                let grain = art::hash(x0 + i, y0 + j, 5) * 0.1;
                let stain = if d > -1.5 { 0.22 * (1.0 + d / 1.5) } else { 0.0 };
                gfx::rect(sx, sy, s, s, mix(mix(pal::PAPER, pal::PAPER_TINT, grain), pal::HALO, stain));
            } else if d < 1.0 {
                gfx::rect(sx, sy, s, s, fade(pal::INK, 0.4 * (1.0 - d)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::map::test_map;

    #[test]
    fn several_local_centres_open_along_a_walking_front() {
        let mut fog = Fog::new();
        let mut s = Spread::default();
        // A column of new cells, the worst case for the old stripe effect.
        let column: Vec<_> = (50..65).map(|y| (64, y)).filter(|&(x, y)| fog.set(x, y)).collect();
        s.add(&column);
        let mut separate = false;
        for _ in 0..180 {
            s.update(1.0 / 60.0);
            let open: Vec<_> = column.iter().map(|&(x, y)| s.depth(x, y, 0.5) > 0.0).collect();
            let islands = usize::from(open[0]) + open.windows(2).filter(|v| !v[0] && v[1]).count();
            separate |= islands >= 2;
        }
        assert!(separate, "ink must open in patches, not as a whole column");
        assert!(!s.active(), "all triggered drops finish even at rest");
        let mut restored = Fog::decode(&fog.encode()).unwrap();
        let mut resumed = Spread::default();
        resumed.add(&restored.reveal_disc(64.5, 60.5, 0.9));
        assert!(!resumed.active(), "old ink must not replay on return or load");
        assert_eq!(s.cover(&fog, 64, 60), 0.0);
        assert_eq!(s.cover(&fog, 65, 60), 1.0);
    }

    #[test]
    fn fronts_cross_chunk_edges_and_the_date_line() {
        let mut s = Spread::default();
        s.update(0.37);
        for x in [63, map::W - 1] {
            for y in 56..72 {
                let here = s.delay(x, y);
                let next = s.delay(x + 1, y + 1);
                assert_eq!(next, s.delay((x + 1).rem_euclid(map::W), y + 1));
                assert!((next - here).abs() <= std::f32::consts::SQRT_2 / Spread::WICK + 1e-5);
            }
        }
    }

    #[test]
    fn coast_distance_changes_sign_at_the_shore() {
        let m = test_map();
        let (px, py) = map::cell_of(2.35, 48.86);
        assert!(coast_at(&m, px, py) > 3.0, "Paris is far inland");
        let (sx, sy) = map::cell_of(-35.0, 40.0);
        assert!(coast_at(&m, sx, sy) < -3.0, "the mid-Atlantic is far out");
        // Walking west from Brittany, the distance crosses zero once, at the coast.
        let (mut x, y) = map::cell_of(-3.0, 48.2);
        while coast_at(&m, x, y) > 0.0 {
            x -= 0.25;
        }
        assert!(m.at_f(x - 0.5, y) == map::OCEAN || m.at_f(x + 0.5, y) != m.at_f(x - 0.5, y));
    }
}

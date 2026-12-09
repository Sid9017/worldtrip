//! Ink vignettes for the chapter leaves. Motifs use a 240-unit square so they
//! keep their proportions when the surrounding layout changes size.

use crate::art::{self, hash};
use crate::gfx::{self, fade, rgb};
use raylib_sys::Color;

const SIZE: f32 = 240.;
const PAPER: Color = rgb(0xF3E6C8);
const RESERVE: Color = rgb(0xF7ECCE);
const STRAW: Color = rgb(0xE1C99A);
const SOOT: Color = rgb(0x302D24);
const BISTRE: Color = rgb(0x65513B);
const MIST: Color = rgb(0x8B8A72);
const WATER: Color = rgb(0xBFBEA3);
const CINNABAR: Color = rgb(0x944637);

type Point = (f32, f32);

/// Draws one stable, seed-varied illustration in a canvas-space rectangle.
pub(super) fn draw(x: f32, y: f32, w: f32, h: f32, scene: &str, seed: u32) {
    if ![x, y, w, h].into_iter().all(f32::is_finite) || w <= 0. || h <= 0. {
        return;
    }
    let pen = Pen { seed };
    gfx::rect(x, y, w, h, PAPER);
    gfx::transformed(x, y, 0., w / SIZE, h / SIZE, || pen.paper());
    let side = w.min(h);
    gfx::transformed(x + (w - side) * 0.5, y + (h - side) * 0.5, 0., side / SIZE, side / SIZE, || {
        match scene {
            "river" => river(pen),
            "city" => city(pen),
            "court" => court(pen),
            "desert" => desert(pen),
            "mountain" => mountain(pen),
            "temple" => temple(pen),
            "ship" => ship(pen),
            "battle" => battle(pen),
            "craft" => craft(pen),
            "book" => book(pen),
            "sky" => sky(pen),
            _ => road(pen),
        }
        pen.wear();
    });
}

fn between(a: Point, b: Point, t: f32) -> Point {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn line(a: Point, b: Point, w: f32, c: Color) {
    gfx::line(a.0, a.1, b.0, b.1, w, c);
}

/// Filled panels and planes whose first vertex sees every edge.
fn fan(points: &[Point], c: Color) {
    for edge in points[1..].windows(2) {
        gfx::tri(points[0], edge[0], edge[1], c);
    }
}

/// Fills beneath an x-ordered contour with separate trapezoids.
fn land(ridge: &[Point], base: f32, c: Color) {
    for pair in ridge.windows(2) {
        let a = pair[0];
        let b = pair[1];
        fan(&[a, b, (b.0, base), (a.0, base)], c);
    }
}

#[derive(Clone, Copy)]
struct Pen {
    seed: u32,
}

impl Pen {
    fn n(self, i: i32, channel: i32) -> f32 {
        hash(i, channel, self.seed)
    }

    fn wiggle(self, i: i32, channel: i32, spread: f32) -> f32 {
        (self.n(i, channel) * 2. - 1.) * spread
    }

    fn paper(self) {
        let stain = rgb(0xA7794F);
        for i in 0..150 {
            let x = 3. + self.n(i, 1) * 231.;
            let y = 4. + self.n(i, 2) * 232.;
            let edge = x.min(SIZE - x).min(y.min(SIZE - y));
            let strength = if edge < 17. { 0.24 } else { 0.14 };
            line((x, y), (x + 0.9 + self.n(i, 3) * 4., y + self.wiggle(i, 4, 1.1)), 0.48, fade(stain, strength));
        }
        // Irregular colonies of foxing gather along the edges of the leaf.
        for (i, (x, y)) in [(17., 23.), (216., 24.), (222., 127.), (29., 214.), (212., 217.)].into_iter().enumerate() {
            let i = i as i32;
            let x = x + self.wiggle(i, 5, 6.);
            let y = y + self.wiggle(i, 6, 6.);
            for j in 0..12 {
                let k = i * 12 + j;
                let a = self.n(k, 7) * std::f32::consts::TAU;
                let d = self.n(k, 8).powi(2) * 13.;
                let r = 0.25 + self.n(k, 9).powi(2) * 1.3;
                let sx = (x + a.cos() * d).clamp(2., SIZE - 2.);
                let sy = (y + a.sin() * d).clamp(2., SIZE - 2.);
                gfx::ellipse(sx, sy, r, r * 0.72, fade(stain, 0.11 + self.n(k, 10) * 0.24));
            }
        }
        let shadow = fade(stain, 0.12);
        self.path(&[(3., 32.), (3., 10.), (5., 5.), (28., 4.), (51., 4.)], 1.05, shadow);
        self.path(&[(237., 201.), (237., 228.), (234., 235.), (209., 236.), (187., 236.)], 1.05, shadow);
    }

    fn wear(self) {
        for i in 0..94 {
            let x = 8. + self.n(i, 11) * 224.;
            let y = 8. + self.n(i, 12) * 224.;
            let r = 0.24 + self.n(i, 13).powi(2) * 0.77;
            gfx::ellipse(x, y, r, r * 0.65, fade(RESERVE, 0.31 + self.n(i, 14) * 0.28));
        }
    }

    fn stroke(self, a: Point, b: Point, w: f32, c: Color) {
        let key = self.seed
            ^ (a.0.to_bits().rotate_left(5))
            ^ (a.1.to_bits().rotate_left(12))
            ^ (b.0.to_bits().rotate_left(20))
            ^ b.1.to_bits();
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        // Leave a narrow, real interruption in some long strokes, so a pale
        // gap shows whichever wash lies beneath the ink.
        if len > 14. && hash(key as i32, 0, self.seed ^ 211) < 0.44 {
            let t = 0.25 + hash(key as i32, 1, self.seed ^ 227) * 0.45;
            let end = between(a, b, t);
            let start = between(a, b, t + (1.2 + w * 0.48) / len);
            art::stroke(a.0, a.1, end.0, end.1, w, c, key);
            art::stroke(start.0, start.1, b.0, b.1, w * 0.83, c, key ^ 19);
        } else if len > 0.01 {
            art::stroke(a.0, a.1, b.0, b.1, w, c, key);
        }
    }

    fn path(self, points: &[Point], w: f32, c: Color) {
        for edge in points.windows(2) {
            self.stroke(edge[0], edge[1], w, c);
        }
    }

    fn outline(self, points: &[Point], w: f32, c: Color) {
        self.path(points, w, c);
        self.stroke(points[points.len() - 1], points[0], w, c);
    }

    fn plane(self, points: &[Point], fill: Color, w: f32, rim: Color) {
        fan(points, fill);
        self.outline(points, w, rim);
    }

    fn shadow_hatch(self, x: f32, y: f32, w: f32, h: f32) {
        art::hatch(x, y, w, h, 4.4, 0.65, fade(BISTRE, 0.46));
    }

    fn cloud(self, x: f32, y: f32, s: f32) {
        let p = |u, v| (x + s * u, y + s * v);
        let c = fade(MIST, 0.73);
        gfx::curve(p(0., 8.), p(11., 10.), p(16., 5.), 0.82, c);
        gfx::curve(p(16., 5.), p(24., -3.), p(33., 5.), 0.82, c);
        gfx::curve(p(33., 5.), p(40., 10.), p(55., 7.), 0.82, c);
        self.stroke(p(11., 13.), p(41., 12.), 0.68, c);
    }

    fn ground(self, x: f32, y: f32, width: f32, depth: f32, channel: i32) {
        for i in 0..17 {
            let xx = x + self.n(i, channel) * (width - 8.);
            let yy = y + self.n(i, channel + 1) * depth;
            let length = 1. + self.n(i, channel + 2) * 8.;
            line((xx, yy), (xx + length, yy - 0.65), 0.78, fade(BISTRE, 0.47));
        }
    }

    fn water(self, x: f32, y: f32, w: f32, d: f32, channel: i32) {
        for i in 0..22 {
            let xx = x + self.n(i, channel) * (w - 19.);
            let yy = y + self.n(i, channel + 1) * d;
            let len = 4. + self.n(i, channel + 2) * 15.;
            let c = fade(MIST, 0.55 + self.n(i, channel + 3) * 0.33);
            gfx::curve((xx, yy), (xx + len * 0.36, yy - 1.6), (xx + len, yy - 0.5), 0.9, c);
        }
    }
}

/// A small robed figure. Signed `s` sets facing; `pose` sets stride and reach.
fn person(pen: Pen, x: f32, y: f32, s: f32, pose: f32, coat: Color) {
    let h = s.abs();
    let p = |u: f32, v: f32| (x + u * s, y + v * h);
    gfx::ellipse(x + s, y, h * 6.4, h * 1.25, fade(BISTRE, 0.26));
    pen.path(&[p(-2., -7.), p(-2. - pose * 2.6, -0.8), p(-0.6 - pose * 2.6, -0.8)], 1.18 * h, SOOT);
    pen.path(&[p(2., -7.), p(2. + pose * 2.8, -1.), p(4. + pose * 2.8, -1.)], 1.25 * h, SOOT);
    pen.plane(
        &[p(-2.6, -19.), p(2.2, -19.5), p(3.3, -14.), p(5.1, -6.5), p(-4.7, -5.5), p(-3.5, -12.)],
        coat,
        1.02 * h,
        SOOT,
    );
    pen.path(&[p(-1.9, -18.5), p(1.6, -14.), p(-0.4, -7.)], 0.84 * h, fade(RESERVE, 0.78));
    pen.path(&[p(1.3, -17.8), p(4.6, -14.3 + pose), p(6. + pose * 3., -16.2 + pose * 2.)], 1.6 * h, SOOT);
    let (cx, cy) = p(0.7, -21.6);
    gfx::circle(cx, cy, 2.3 * h, STRAW);
    gfx::ring(cx, cy, 1.64 * h, 2.45 * h, 5., 315., SOOT);
    pen.plane(&[p(-4.9, -23.), p(-2.1, -25.9), p(1.2, -26.7), p(4.7, -23.4)], SOOT, 0.63 * h, SOOT);
}

/// Boughs carry flattened, scalloped pads of needles.
fn pine(pen: Pen, x: f32, y: f32, s: f32, c: Color) {
    let p = |u, v| (x + s * u, y + s.abs() * v);
    let sh = s.abs();
    pen.path(&[p(-1., 0.), p(2., -12.), p(-2., -23.), p(3., -36.), p(8., -46.)], 2.3 * sh, c);
    pen.path(&[p(2.6, -1.), p(4.6, -12.), p(1., -22.), p(3.8, -31.)], 0.84 * sh, c);
    for (u, v, dir) in [(-15., -25., -1.), (15., -32., 1.), (-9., -42., -1.), (17., -45., 1.)] {
        pen.path(&[p(0., v + 7.), p(u * 0.62, v + 2.), p(u, v)], 1.15 * sh, c);
        for j in 0..4 {
            let q = j as f32 * dir;
            let (cx, cy) = p(u + q * 3.6, v + (q.abs() - 1.).powi(2) * 0.7 - 2.4);
            gfx::ellipse(cx, cy, 3.45 * sh, (1.45 + j as f32 * 0.19) * sh, c);
        }
        let a = p(u - dir * 4., v + 1.9);
        let b = p(u + dir * 12., v + 0.3);
        pen.stroke(a, b, 0.68 * sh, c);
    }
}

/// Tile ribs follow the sweep of the roof out to its lifted eaves.
fn roof(pen: Pen, x: f32, y: f32, w: f32, h: f32, dark: Color) {
    let p = |u, v| (x + u * w, y + v * h);
    // Separate the flared eaves from the trapezoid above them.
    fan(&[p(-0.24, 0.), p(0.24, 0.), p(0.35, 0.64), p(-0.35, 0.64)], dark);
    fan(&[p(-0.35, 0.64), p(0.35, 0.64), p(0.5, 0.67), p(0.44, 0.94), p(-0.43, 0.98), p(-0.5, 0.71)], dark);
    pen.path(
        &[
            p(-0.5, 0.71),
            p(-0.36, 0.64),
            p(-0.30, 0.36),
            p(-0.24, 0.),
            p(0.24, 0.),
            p(0.3, 0.37),
            p(0.35, 0.64),
            p(0.5, 0.67),
        ],
        1.39,
        SOOT,
    );
    pen.path(&[p(-0.5, 0.71), p(-0.43, 0.98), p(-0.14, 1.05), p(0.21, 1.02), p(0.44, 0.94), p(0.5, 0.67)], 1.7, SOOT);
    pen.path(
        &[p(-0.25, 0.01), p(-0.27, -0.17), p(-0.23, -0.08), p(0.23, -0.08), p(0.27, -0.19), p(0.25, 0.01)],
        1.28,
        SOOT,
    );
    for i in -5..=5 {
        let u = i as f32 * 0.073;
        let a = p(u * 0.58, 0.09);
        let b = p(u, 0.78 + (1. - (i as f32 / 5.).abs()) * 0.11);
        gfx::curve(a, p(u * 0.68, 0.61), b, 0.73, fade(RESERVE, 0.65));
    }
    pen.stroke(p(-0.41, 0.87), p(0.42, 0.85), 0.67, fade(RESERVE, 0.6));
}

fn river(pen: Pen) {
    let bend = pen.wiggle(0, 20, 8.);
    pen.cloud(22., 53., 0.86);
    pen.cloud(146., 67. + bend * 0.5, 1.24);
    let hills = [
        (10., 111.),
        (28., 92.),
        (45., 96.),
        (66., 74.),
        (88., 89.),
        (111., 110.),
        (142., 116.),
        (174., 104.),
        (193., 86.),
        (227., 114.),
    ];
    land(&hills, 126., fade(MIST, 0.18));
    pen.path(&hills, 1.1, fade(MIST, 0.76));
    gfx::ellipse(119., 164., 101., 37., fade(WATER, 0.36));
    pen.water(13., 125., 213., 86., 21);
    let left_bank = [(10., 130.), (35., 124.), (67., 122.), (100., 129.), (126., 132.), (147., 128.)];
    pen.path(&left_bank, 1.35, BISTRE);
    pen.path(&[(12., 138.), (43., 134.), (62., 135.), (84., 132.)], 0.95, MIST);
    for i in 0..10 {
        let x = 153. + i as f32 * 6.6;
        let depth = 20. * (std::f32::consts::PI * i as f32 / 9.).sin().max(0.);
        let yy = 131. - depth;
        pen.stroke((x, yy - 1.), (x + 1., yy + 6.), 1.05, BISTRE);
    }
    gfx::curve((147., 132.), (184., 88.), (219., 131.), 2.4, SOOT);
    gfx::curve((149., 136.), (185., 98.), (218., 135.), 1.2, BISTRE);
    gfx::curve((146., 126.), (182., 82.), (220., 125.), 1.1, BISTRE);
    let x = 112. + bend;
    let y = 166.;
    let p = |u, v| (x + u, y + v);
    person(pen, x - 18., y + 2., 0.77, 0.8, CINNABAR);
    pen.stroke(p(-37., 25.), p(-4., -30.), 1.16, SOOT);
    pen.plane(
        &[p(-42., 0.), p(-11., 3.), p(22., 2.), p(42., -5.), p(32., 7.), p(21., 11.), p(-27., 10.)],
        BISTRE,
        1.4,
        SOOT,
    );
    pen.stroke(p(-30., 5.), p(27., 6.), 0.82, STRAW);
    pen.path(&[p(-9., 1.), p(-4., -7.), p(5., -12.), p(13., -11.), p(23., 1.)], 1.65, SOOT);
    for i in 0..6 {
        let j = i as f32;
        pen.stroke(p(-3. + j * 3.1, -6. - j.min(2.) * 2.), p(j * 3.8 - 3., 1.), 0.73, BISTRE);
    }
    // Reeds frame the low bank while retaining the blank channel between them.
    for (i, (x, y)) in [(23., 202.), (41., 210.), (211., 202.)].into_iter().enumerate() {
        for j in 0..8 {
            let a = j as f32;
            let tip = (x + (a - 3.5) * 3.8, y - 8. - pen.n(i as i32, 40 + j) * 23.);
            gfx::curve((x + a * 0.66, y), (x + a - 3., y - 15.), tip, 0.82, BISTRE);
            if j % 3 == 0 {
                gfx::ellipse(tip.0, tip.1 + 0.6, 1.05, 2.3, SOOT);
            }
        }
    }
}

fn city(pen: Pen) {
    let offset = pen.wiggle(0, 50, 6.);
    pen.cloud(17., 47., 0.82);
    pen.cloud(151., 57. + offset, 1.21);
    let distant = fade(MIST, 0.55);
    for (i, (x, y, s)) in
        [(28., 121., 0.87), (53., 114., 0.73), (180., 111., 0.68), (208., 131., 0.9)].into_iter().enumerate()
    {
        let y = y + pen.wiggle(i as i32, 51, 4.);
        gfx::rect(x - 10. * s, y, 20. * s, 29. * s, fade(STRAW, 0.64));
        let top = [(x - 17. * s, y + 2.), (x - 6. * s, y - 11. * s), (x + 5. * s, y - 12. * s), (x + 17. * s, y + 2.)];
        fan(&top, distant);
        pen.path(&top, 1.02, BISTRE);
    }
    let wall = [(13., 139.), (88., 130.), (173., 129.), (226., 140.), (226., 170.), (88., 181.), (13., 168.)];
    pen.plane(&wall, STRAW, 1.6, SOOT);
    for row in 0..4 {
        let y = 144. + row as f32 * 7.;
        pen.path(&[(15., y + 2.), (83., y), (168., y - 2.), (224., y + 1.)], 0.78, fade(BISTRE, 0.72));
        for i in 0..16 {
            let x = 19. + i as f32 * 12.7 + (row % 2) as f32 * 4.;
            if !(88. ..=154.).contains(&x) {
                line((x, y + 1.), (x, y + 6.), 0.66, fade(BISTRE, 0.55));
            }
        }
    }
    gfx::rect(86., 111., 69., 67., STRAW);
    pen.shadow_hatch(128., 121., 26., 54.);
    pen.path(&[(86., 115.), (86., 179.), (155., 177.), (155., 115.)], 1.6, SOOT);
    gfx::circle(121., 151., 14.5, SOOT);
    gfx::rect(106.5, 151., 29., 26.5, SOOT);
    gfx::curve((111., 174.), (119., 157.), (132., 175.), 0.8, fade(STRAW, 0.69));
    for x in [92., 103., 117., 132., 147.] {
        gfx::rect(x, 113., 2.6, 15., BISTRE);
    }
    roof(pen, 121., 90. + offset * 0.3, 111., 24., SOOT);
    gfx::rect(99., 81. + offset * 0.3, 44., 12., BISTRE);
    for j in 0..5 {
        let x = 103. + j as f32 * 8.6;
        line((x, 83. + offset * 0.3), (x, 90. + offset * 0.3), 0.77, STRAW);
    }
    roof(pen, 121., 66. + offset * 0.3, 75., 18., BISTRE);
    for (x, y) in [(90., 122.), (152., 122.)] {
        line((x, y - 6.), (x, y - 2.), 0.72, SOOT);
        gfx::ellipse(x, y + 1., 2.65, 3.6, CINNABAR);
        line((x, y + 4.), (x, y + 8.), 0.72, BISTRE);
    }
    pen.path(&[(101., 178.), (87., 195.), (60., 219.)], 1.03, BISTRE);
    pen.path(&[(136., 177.), (151., 193.), (178., 216.)], 1.03, BISTRE);
    pen.ground(15., 181., 209., 33., 53);
    person(pen, 98. + offset, 198., -0.72, 0.9, BISTRE);
    person(pen, 131., 209., 0.87, 0.4, CINNABAR);
}

fn court(pen: Pen) {
    let shift = pen.wiggle(0, 60, 6.);
    // View from the threshold, with a dais framed by dark lacquered posts.
    let lintel = [(19., 46.), (221., 43.), (222., 58.), (18., 62.)];
    pen.plane(&lintel, SOOT, 1.1, SOOT);
    pen.stroke((22., 52.), (216., 49.), 0.84, STRAW);
    for x in [26., 202.] {
        gfx::rect(x, 57., 13., 125., BISTRE);
        gfx::rect(x + 8., 57., 5., 125., SOOT);
        pen.stroke((x + 3., 62.), (x + 2.7, 179.), 1.08, STRAW);
        pen.plane(&[(x - 6., 177.), (x + 17., 177.), (x + 20., 185.), (x - 8., 186.)], STRAW, 1.31, SOOT);
    }
    gfx::rect(83., 72., 75., 61., fade(STRAW, 0.56));
    art::rect_line(83., 72., 75., 61., 1.3, BISTRE);
    let gauze = fade(BISTRE, 0.35);
    for i in 0..6 {
        let x = 88. + i as f32 * 13.;
        line((x, 76.), (x, 127.), 0.61, gauze);
    }
    art::circle_line(121., 100., 15.2, 1.4, CINNABAR);
    pen.cloud(101., 93., 0.74);
    pen.cloud(104., 103., 0.57);
    for (i, half) in [31., 42., 53.].into_iter().enumerate() {
        let y = 136. + i as f32 * 8.;
        pen.plane(
            &[(121. - half, y), (121. + half, y), (125. + half, y + 7.), (117. - half, y + 7.)],
            STRAW,
            1.32,
            BISTRE,
        );
        pen.stroke((123. - half, y + 4.), (119. + half, y + 4.), 0.8, fade(BISTRE, 0.63));
    }
    person(pen, 121. + shift * 0.35, 137., -1.04, 0., CINNABAR);
    pen.plane(&[(96., 123.), (147., 123.), (145., 132.), (98., 132.)], BISTRE, 1.38, SOOT);
    line((100., 132.), (100., 143.), 2.1, SOOT);
    line((143., 132.), (143., 143.), 2.1, SOOT);
    let runner = [(109., 159.), (137., 159.), (179., 221.), (59., 221.)];
    pen.plane(&runner, fade(CINNABAR, 0.31), 1.1, fade(CINNABAR, 0.87));
    pen.path(&[(112., 162.), (67., 218.), (169., 218.), (134., 162.)], 0.8, fade(CINNABAR, 0.7));
    for i in 0..3 {
        let d = 7. + i as f32 * 4.;
        let y = 168. + i as f32 * 16.;
        pen.outline(&[(121., y), (121. + d, y + 7.), (121., y + 13.), (121. - d, y + 7.)], 0.73, CINNABAR);
    }
    for (x, s) in [(68. + shift, 1.12), (179. + shift, -1.04)] {
        person(pen, x, 193., s, 0.1, BISTRE);
        pen.stroke((x + 4. * s, 176.), (x + 10. * s, 162.), 1.92, STRAW);
        pen.stroke((x + 4. * s, 176.), (x + 10. * s, 162.), 0.62, SOOT);
    }
    pen.ground(18., 192., 202., 27., 62);
}

fn dunes(pen: Pen, ridge: &[Point], y: f32, fill: Color, c: Color) {
    land(ridge, y, fill);
    pen.path(ridge, 1.1, c);
}

/// A Bactrian camel in profile, with the lead and load kept distinct.
fn camel(pen: Pen, x: f32, y: f32, s: f32) {
    let h = s.abs();
    let p = |u, v| (x + s * u, y + h * v);
    for (a, b, c) in [(-12., -15., -15.), (-7., -4., -6.), (9., 11., 12.), (14., 18., 16.)] {
        pen.path(&[p(a, -14.), p(b, -7.), p(c, -0.7), p(c + 2.2, -0.7)], 1.45 * h, SOOT);
    }
    let back = [p(-18., -17.), p(-13., -24.), p(-7., -27.), p(-2., -22.), p(4., -26.), p(9., -27.), p(15., -20.)];
    for pair in back.windows(2) {
        fan(&[pair[0], pair[1], (pair[1].0, y - 16. * h), (pair[0].0, y - 16. * h)], STRAW);
    }
    fan(&[p(-18., -17.), p(15., -20.), p(13., -13.), p(-11., -12.)], STRAW);
    pen.path(&back, 1.3 * h, SOOT);
    pen.path(&[p(-18., -17.), p(-11., -12.), p(6., -12.), p(13., -13.)], 1.3 * h, SOOT);
    pen.plane(
        &[
            p(9., -18.),
            p(16., -26.),
            p(20., -36.),
            p(22., -39.),
            p(28., -37.),
            p(30., -34.),
            p(23., -33.),
            p(19., -21.),
            p(13., -13.),
        ],
        STRAW,
        1.25 * h,
        SOOT,
    );
    pen.stroke(p(21., -38.), p(20., -41.), 1.2 * h, SOOT);
    gfx::circle(p(24., -36.4).0, p(24., -36.4).1, 0.7 * h, SOOT);
    gfx::curve(p(-17., -18.), p(-22., -15.), p(-20., -10.), 1.1 * h, SOOT);
    pen.plane(&[p(-10., -24.), p(5., -24.), p(4., -14.), p(-9., -14.)], CINNABAR, 0.9 * h, SOOT);
    for i in 0..4 {
        let u = -8. + i as f32 * 3.1;
        line(p(u, -23.), p(u - 0.8, -15.), 0.59 * h, STRAW);
    }
}

fn desert(pen: Pen) {
    let shift = pen.wiggle(0, 70, 11.);
    gfx::circle(165. + shift, 66., 23., fade(STRAW, 0.75));
    gfx::ring(165. + shift, 66., 22.5, 23.4, 225., 435., fade(CINNABAR, 0.48));
    pen.cloud(22., 68., 1.04);
    let far = [
        (11., 126.),
        (29., 114.),
        (49., 106.),
        (64., 103.),
        (81., 107.),
        (102., 119.),
        (122., 125.),
        (147., 120.),
        (171., 106.),
        (189., 101.),
        (205., 105.),
        (230., 119.),
    ];
    dunes(pen, &far, 157., fade(STRAW, 0.47), fade(MIST, 0.74));
    let middle =
        [(10., 163.), (38., 157.), (68., 148.), (107., 137.), (132., 134.), (160., 137.), (194., 145.), (229., 139.)];
    dunes(pen, &middle, 189., fade(STRAW, 0.57), fade(BISTRE, 0.66));
    gfx::curve((10., 184.), (76., 130.), (167., 185.), 1.4, BISTRE);
    gfx::curve((46., 213.), (127., 205.), (229., 157.), 1.45, BISTRE);
    gfx::curve((119., 224.), (186., 205.), (229., 198.), 1.08, BISTRE);
    for i in 0..14 {
        let t = i as f32;
        let x = 13. + t * 4.5;
        let y = 185. - t * 2.1 + t * t * 0.05;
        pen.stroke((x, y), (x - 1., y + 3. + pen.n(i, 71) * 5.), 0.75, fade(BISTRE, 0.62));
    }
    camel(pen, 68. + shift, 177., 0.68);
    camel(pen, 109. + shift, 176., 0.79);
    camel(pen, 156. + shift, 169., 0.73);
    person(pen, 188. + shift, 166., 0.8, 1.05, BISTRE);
    gfx::curve((177. + shift, 144.), (184. + shift, 155.), (194. + shift, 154.), 0.76, BISTRE);
    pen.ground(15., 192., 208., 33., 72);
}

fn mountain(pen: Pen) {
    let shift = pen.wiggle(0, 80, 10.);
    let distant = [
        (12., 124.),
        (34., 98.),
        (49., 108.),
        (70., 81.),
        (87., 94.),
        (121., 130.),
        (148., 121.),
        (162., 96.),
        (183., 73.),
        (200., 97.),
        (228., 116.),
    ];
    land(&distant, 164., fade(MIST, 0.26));
    pen.path(&distant, 1.3, fade(MIST, 0.77));
    let crest = [
        (16., 167.),
        (38., 135.),
        (53., 132.),
        (68., 102.),
        (78., 96.),
        (88., 63.),
        (103., 51. + shift),
        (115., 68.),
        (123., 92.),
        (133., 94.),
        (147., 129.),
        (169., 149.),
        (189., 161.),
        (204., 169.),
    ];
    land(&crest, 185., fade(STRAW, 0.64));
    pen.path(&crest, 2.0, SOOT);
    let fault = [(103., 52. + shift), (98., 78.), (105., 92.), (96., 111.), (105., 119.), (99., 132.), (123., 152.)];
    pen.path(&fault, 1.3, BISTRE);
    for (i, &(a, b)) in
        [(fault[1], fault[2]), (fault[2], fault[3]), (fault[3], fault[4]), (fault[4], fault[6])].iter().enumerate()
    {
        for j in 0..5 {
            let pt = between(a, b, 0.13 + j as f32 * 0.17);
            let d = 9. + i as f32 * 4. + pen.n(j, 81 + i as i32) * 6.;
            pen.stroke(pt, (pt.0 + d, pt.1 + d * 0.94), 0.86, fade(BISTRE, 0.74));
        }
    }
    pen.path(&[(31., 153.), (47., 149.), (58., 139.), (72., 115.), (77., 113.)], 1.1, BISTRE);
    pen.path(&[(52., 167.), (70., 156.), (75., 143.), (88., 131.)], 1.0, BISTRE);
    // Reserved paper crosses the foot of the mountain like valley mist.
    gfx::ellipse(117., 175., 100., 9., PAPER);
    gfx::ellipse(145., 166., 70., 5.5, PAPER);
    pen.cloud(27., 165., 0.84);
    pen.cloud(151., 162., 1.32);
    pen.path(
        &[(24., 220.), (45., 208.), (67., 207.), (75., 201.), (99., 199.), (120., 190.), (145., 189.)],
        1.45,
        SOOT,
    );
    for i in 0..16 {
        let x = 33. + i as f32 * 6.4;
        let y = 215. - i as f32 * 1.64 + pen.wiggle(i, 86, 1.8);
        pen.stroke((x, y), (x + 3., y + 3. + pen.n(i, 87) * 4.), 0.85, BISTRE);
    }
    pine(pen, 198., 215., -1.18, SOOT);
    person(pen, 95. + shift * 0.32, 200., 0.64, 0.72, CINNABAR);
    pen.ground(21., 217., 199., 9., 88);
}

fn temple(pen: Pen) {
    let dx = pen.wiggle(0, 90, 5.);
    pen.cloud(15., 74., 0.91);
    pen.cloud(173., 82., 0.81);
    pine(pen, 63., 154., 0.94, fade(MIST, 0.91));
    pine(pen, 182., 154., -1.11, fade(MIST, 0.91));
    let terrace = [(21., 173.), (49., 154.), (189., 154.), (220., 173.), (220., 179.), (20., 180.)];
    fan(&[terrace[1], terrace[2], terrace[3], terrace[4], terrace[5], terrace[0]], STRAW);
    pen.outline(&terrace, 1.3, BISTRE);
    let x = 121. + dx;
    gfx::rect(x - 38., 100., 76., 56., STRAW);
    gfx::rect(x - 15., 109., 30., 47., SOOT);
    pen.stroke((x, 115.), (x, 153.), 0.76, fade(STRAW, 0.57));
    for u in [-34., -21., 21., 34.] {
        gfx::rect(x + u - 2., 102., 4., 54., CINNABAR);
        pen.stroke((x + u + 1.4, 104.), (x + u + 1.4, 155.), 1.04, SOOT);
    }
    for u in [-28., 28.] {
        for j in 0..5 {
            let y = 112. + j as f32 * 6.;
            line((x + u - 4., y), (x + u + 4., y), 0.78, BISTRE);
        }
    }
    roof(pen, x, 79., 108., 25., SOOT);
    gfx::rect(x - 24., 72., 48., 9., CINNABAR);
    roof(pen, x, 57., 73., 18., BISTRE);
    pen.stroke((x, 54.), (x, 45.), 1.36, SOOT);
    gfx::circle(x, 44., 1.8, BISTRE);
    // A stair spreads toward the viewer. Its two rails frame the pilgrim.
    let stair = [(x - 25., 159.), (x + 24., 159.), (x + 52., 217.), (x - 52., 217.)];
    pen.plane(&stair, STRAW, 1.2, SOOT);
    for j in 1..=8 {
        let t = (j as f32 / 9.).powf(1.16);
        let l = between(stair[0], stair[3], t);
        let r = between(stair[1], stair[2], t);
        pen.stroke(l, r, 1.14, BISTRE);
        line((l.0 + 4., l.1 + 2.1), (r.0 - 7., r.1 + 2.1), 0.65, fade(BISTRE, 0.45));
    }
    for (u, v) in [(-1., -1.), (1., 1.)] {
        for j in 0..5 {
            let t = j as f32 / 4.;
            let px = x + u * (28. + 27. * t);
            let py = 158. + 59. * t;
            pen.stroke((px, py), (px + v, py - 10. - t * 4.), 1.75, BISTRE);
        }
        pen.stroke((x + u * 29., 147.), (x + u * 56., 204.), 1.3, SOOT);
    }
    pine(pen, 41., 207., 1.0, SOOT);
    pine(pen, 197., 217., -0.98, SOOT);
    person(pen, x + 9., 202., -0.86, 0.55, CINNABAR);
    pen.ground(13., 218., 214., 9., 92);
}

/// A battened sail in profile. The forward leech billows from its mast.
fn sail(pen: Pen, x: f32, top: f32, depth: f32, breadth: f32, pull: f32) {
    let left = |t: f32| (x + t * 7. - (t * std::f32::consts::PI).sin() * 3., top + depth * t);
    let right = |t: f32| {
        (
            x + breadth * (0.49 + 0.39 * t + 0.14 * (t * std::f32::consts::PI).sin()) + pull * t,
            top + depth * t + 6. + 7. * t,
        )
    };
    for i in 0..6 {
        let a = i as f32 / 6.;
        let b = (i + 1) as f32 / 6.;
        fan(&[left(a), right(a), right(b), left(b)], if i % 2 == 0 { STRAW } else { PAPER });
        pen.stroke(left(a), left(b), 1.32, SOOT);
        pen.stroke(right(a), right(b), 1.28, SOOT);
        let l = left(a);
        let r = right(a);
        gfx::curve(l, ((l.0 + r.0) * 0.5, (l.1 + r.1) * 0.5 + 4.), r, 1.22, BISTRE);
        for j in 0..4 {
            let from = between(left(a), left(b), 0.21 + j as f32 * 0.18);
            line((from.0 + 3., from.1), (from.0 + 10. + j as f32, from.1 + 3.), 0.68, fade(BISTRE, 0.57));
        }
    }
    pen.stroke(left(1.), right(1.), 1.55, SOOT);
}

fn ship(pen: Pen) {
    let gust = pen.wiggle(0, 100, 8.);
    pen.cloud(14., 74., 0.94);
    pen.cloud(163., 48., 1.0);
    gfx::ellipse(120., 184., 105., 34., fade(WATER, 0.45));
    pen.stroke((12., 139.), (227., 140.), 0.73, fade(MIST, 0.65));
    pen.water(12., 143., 214., 78., 101);
    for i in 0..3 {
        let x = 14. + i as f32 * 29.;
        gfx::curve(
            (x, 201. + i as f32 * 5.),
            (x + 11., 193. + i as f32 * 5.),
            (x + 28., 200. + i as f32 * 5.),
            0.99,
            MIST,
        );
    }
    // Standing rigging lies behind the sails, the crew in front of it.
    pen.path(&[(41., 160.), (77., 72.), (93., 176.), (118., 39.), (198., 158.)], 0.9, BISTRE);
    sail(pen, 77., 78., 58., 30., gust * 0.43);
    sail(pen, 119., 50., 89., 63., gust);
    pen.stroke((119., 42.), (125., 169.), 2.3, SOOT);
    pen.stroke((77., 69.), (83., 164.), 1.7, SOOT);
    let tail = 145. + gust;
    pen.plane(
        &[(119., 40.), (131., 35.), (tail, 38.), (tail - 4., 42.), (130., 40.), (119., 46.)],
        CINNABAR,
        0.92,
        BISTRE,
    );
    person(pen, 61., 164., 0.64, 0.2, CINNABAR);
    person(pen, 187., 163., -0.73, 0.8, BISTRE);
    let hull = [
        (35., 154.),
        (59., 159.),
        (112., 165.),
        (162., 162.),
        (192., 154.),
        (209., 142.),
        (200., 167.),
        (181., 184.),
        (146., 194.),
        (82., 192.),
        (53., 181.),
    ];
    // The upper edge curves into a concavity; use the keel as the fan anchor.
    let keel_fan = [hull[8], hull[9], hull[10], hull[0], hull[1], hull[2], hull[3], hull[4], hull[5], hull[6], hull[7]];
    pen.plane(&keel_fan, BISTRE, 1.95, SOOT);
    pen.path(&[(44., 162.), (70., 169.), (115., 173.), (166., 170.), (191., 160.), (203., 150.)], 1.04, STRAW);
    pen.path(&[(56., 177.), (86., 184.), (132., 188.), (169., 183.), (187., 173.)], 0.76, fade(STRAW, 0.76));
    for i in 0..15 {
        let x = 60. + i as f32 * 8.5;
        let y = 173. + (std::f32::consts::PI * i as f32 / 14.).sin() * 4.;
        line((x, y), (x + 2., y + 5.), 0.8, fade(SOOT, 0.83));
    }
    pen.water(95., 199., 128., 23., 105);
}

fn standard(pen: Pen, x: f32, y: f32, height: f32, wind: f32, color: Color) {
    let tip = (x - 4., y - height);
    let a = tip.0;
    let b = tip.1;
    pen.stroke((x, y), tip, 1.75, SOOT);
    gfx::circle(a, b, 1.8, SOOT);
    let flag = [
        (a, b + 4.),
        (a + 15., b + 5. + wind),
        (a + 34., b + wind),
        (a + 28., b + 12. + wind),
        (a + 35., b + 21. + wind),
        (a + 14., b + 25. + wind),
        (a + 1., b + 23.),
    ];
    fan(&[flag[0], flag[1], flag[5], flag[6]], color);
    fan(&[flag[1], flag[2], flag[3], flag[4], flag[5]], color);
    pen.outline(&flag, 1.02, SOOT);
    pen.path(&[(a + 5., b + 9.), (a + 15., b + 11. + wind), (a + 27., b + 7. + wind)], 0.81, fade(RESERVE, 0.79));
    pen.path(&[(a + 5.5, b + 18.), (a + 15., b + 20. + wind), (a + 25., b + 17. + wind)], 0.71, fade(RESERVE, 0.79));
}

fn battle(pen: Pen) {
    let wind = pen.wiggle(0, 110, 5.);
    pen.cloud(19., 57., 1.03);
    pen.cloud(144., 70., 1.28);
    let line_of_hills = [
        (10., 128.),
        (33., 121.),
        (54., 109.),
        (78., 116.),
        (105., 110.),
        (129., 121.),
        (146., 122.),
        (174., 110.),
        (202., 110.),
        (230., 126.),
    ];
    land(&line_of_hills, 161., fade(MIST, 0.21));
    pen.path(&line_of_hills, 1.13, MIST);
    for i in 0..8 {
        let x = 31. + i as f32 * 24.5 + pen.wiggle(i, 111, 4.);
        let y = 143. + pen.wiggle(i, 112, 6.);
        person(pen, x, y, if i % 2 == 0 { 0.47 } else { -0.54 }, 0.4, MIST);
    }
    pen.cloud(21., 146., 1.56);
    pen.cloud(126., 149., 1.51);
    let field = [(10., 185.), (35., 177.), (70., 183.), (107., 180.), (146., 185.), (181., 179.), (228., 186.)];
    land(&field, 219., fade(STRAW, 0.52));
    pen.path(&field, 1.12, BISTRE);
    // Mustering lines and wind-whipped banners tell the scene at a distance.
    standard(pen, 68., 205., 114., wind, CINNABAR);
    standard(pen, 169., 195., 96., wind * 0.71, BISTRE);
    art::rider(132. + wind, 196., 1., 0., false, 1.67);
    person(pen, 59., 211., 1.11, 0.4, BISTRE);
    person(pen, 177., 207., -0.95, 0.35, CINNABAR);
    person(pen, 207., 197., -0.81, 0.75, BISTRE);
    for (x, y, s) in [(53., 197., 1.), (181., 195., 0.87), (209., 186., 0.73)] {
        let r = 5.5 * s;
        gfx::ellipse(x, y, r, r * 1.22, STRAW);
        art::circle_line(x, y, r, 0.86, SOOT);
        art::circle_line(x, y, r * 0.67, 0.66, BISTRE);
        gfx::circle(x, y, r * 0.19, SOOT);
    }
    pen.ground(14., 199., 213., 27., 113);
}

fn vessel(pen: Pen, x: f32, y: f32, s: f32, color: Color) {
    let p = |u, v| (x + u * s, y + v * s);
    let body = [
        (-9., -31.),
        (9., -31.),
        (9., -24.),
        (17., -17.),
        (20., -9.),
        (16., -2.),
        (11., 0.),
        (-11., 0.),
        (-16., -2.),
        (-20., -9.),
        (-17., -17.),
        (-9., -24.),
    ];
    let body = body.map(|(u, v)| p(u, v));
    // Only the shoulders are indented. Use the middle of the body for fill.
    for i in 0..body.len() {
        gfx::tri(p(0., -15.), body[i], body[(i + 1) % body.len()], color);
    }
    pen.outline(&body, 1.15 * s, SOOT);
    gfx::ellipse(x, y - 32. * s, 11. * s, 2.5 * s, SOOT);
    gfx::curve(p(-9.5, -32.2), p(0., -34.3), p(9.4, -32.2), 0.82 * s, fade(RESERVE, 0.8));
    for v in [-18., -5.] {
        gfx::curve(p(-16.5, v), p(0., v + 3.8), p(16.5, v), 0.75 * s, fade(RESERVE, 0.8));
    }
    for i in 0..5 {
        let u = -10. + i as f32 * 4.7;
        pen.path(&[p(u - 2., -11.), p(u, -14.), p(u + 2., -11.), p(u, -8.), p(u - 2., -11.)], 0.64 * s, SOOT);
    }
}

fn craft(pen: Pen) {
    let placement = pen.wiggle(0, 120, 8.);
    // Shelf stock and window lattice put the wheel inside a workshop.
    gfx::rect(28., 52., 61., 71., fade(STRAW, 0.52));
    art::rect_line(28., 52., 61., 71., 1.8, BISTRE);
    for i in 1..4 {
        let x = 28. + i as f32 * 15.25;
        let y = 52. + i as f32 * 17.75;
        pen.stroke((x, 54.), (x, 120.), 0.96, fade(BISTRE, 0.71));
        pen.stroke((30., y), (87., y), 0.96, fade(BISTRE, 0.71));
    }
    pen.stroke((137., 102.), (218., 101.), 3.6, BISTRE);
    pen.stroke((146., 108.), (207., 107.), 0.89, BISTRE);
    vessel(pen, 157., 99., 0.65, WATER);
    vessel(pen, 185. + placement * 0.45, 99., 0.74, STRAW);
    vessel(pen, 208., 100., 0.44, CINNABAR);
    let figure = [(66., 144.), (81., 136.), (94., 140.), (109., 158.), (101., 178.), (81., 182.), (62., 174.)];
    pen.plane(&figure, BISTRE, 1.9, SOOT);
    gfx::ellipse(88., 127., 9., 11.5, STRAW);
    pen.path(&[(84., 138.), (92., 138.), (95., 131.), (100., 130.), (96., 125.)], 0.98, SOOT);
    gfx::ellipse(86., 121., 10., 6.6, SOOT);
    gfx::circle(80., 114., 4.2, SOOT);
    pen.path(&[(76., 155.), (79., 166.), (89., 174.)], 1., fade(RESERVE, 0.7));
    pen.path(&[(75., 181.), (60., 186.), (55., 205.), (65., 205.)], 5.5, SOOT);
    pen.path(&[(90., 179.), (103., 185.), (100., 206.), (112., 207.)], 5.5, SOOT);
    pen.stroke((62., 195.), (88., 195.), 2.4, BISTRE);
    gfx::ellipse(151., 207., 29., 5., SOOT);
    gfx::rect(146., 168., 10., 39., BISTRE);
    pen.stroke((150., 173.), (149., 205.), 0.94, STRAW);
    gfx::ellipse(152., 169., 27., 5., SOOT);
    gfx::ellipse(152., 166., 26., 4.5, STRAW);
    vessel(pen, 149. + placement * 0.32, 165., 0.91, CINNABAR);
    let reach = [(95., 146.), (109., 157.), (129., 156.), (135. + placement * 0.32, 149.)];
    pen.path(&reach, 5.05, SOOT);
    pen.path(&reach[1..], 2.55, STRAW);
    pen.path(&[(91., 151.), (106., 164.), (130., 162.)], 3.95, SOOT);
    line((123., 162.), (131., 161.5), 2.5, STRAW);
    vessel(pen, 197., 204., 0.98, WATER);
    pen.ground(17., 207., 204., 19., 122);
}

fn road(pen: Pen) {
    let dx = pen.wiggle(0, 130, 7.);
    pen.cloud(20., 51., 1.11);
    pen.cloud(168., 75., 0.94);
    let hills = [
        (11., 119.),
        (29., 107.),
        (48., 110.),
        (70., 95.),
        (82., 99.),
        (104., 115.),
        (123., 115.),
        (162., 100.),
        (193., 108.),
        (213., 99.),
        (229., 107.),
    ];
    land(&hills, 143., fade(MIST, 0.28));
    pen.path(&hills, 1.06, MIST);
    // A tiny waystation at the bend gives the path a destination.
    gfx::rect(151., 114., 35., 24., STRAW);
    gfx::rect(165., 122., 8., 16., BISTRE);
    roof(pen, 168., 102., 46., 15., BISTRE);
    let left = [
        (162., 138.),
        (137., 142.),
        (110., 148.),
        (93., 158.),
        (89., 167.),
        (94., 177.),
        (86., 189.),
        (60., 202.),
        (24., 220.),
    ];
    let right = [
        (179., 138.),
        (157., 146.),
        (136., 151.),
        (124., 160.),
        (124., 168.),
        (133., 178.),
        (133., 189.),
        (121., 208.),
        (102., 224.),
    ];
    for (l, r) in left.windows(2).zip(right.windows(2)) {
        fan(&[l[0], r[0], r[1], l[1]], fade(STRAW, 0.67));
    }
    pen.path(&left, 1.55, BISTRE);
    pen.path(&right, 1.39, BISTRE);
    for (i, (l, r)) in left.iter().zip(right.iter()).enumerate().skip(2) {
        let j = i as i32;
        let x = between(*l, *r, 0.2 + pen.n(j, 131) * 0.36);
        let end = between(*l, *r, 0.65 + pen.n(j, 132) * 0.24);
        pen.stroke((x.0, x.1 + 2.), (end.0, end.1 + 1.), 0.71, fade(BISTRE, 0.53));
    }
    pine(pen, 43., 185., 1.06, SOOT);
    pine(pen, 63., 159., 0.68, fade(BISTRE, 0.87));
    let stone = [(168., 208.), (174., 181.), (180., 175.), (191., 178.), (195., 207.), (186., 211.)];
    pen.plane(&stone, WATER, 1.5, SOOT);
    pen.path(&[(181., 176.), (184., 192.), (186., 209.)], 0.96, BISTRE);
    for (x, y, l) in [(175., 188., 4.), (175., 193., 6.), (174., 198., 5.)] {
        line((x, y), (x + l, y - 1.), 0.85, BISTRE);
    }
    person(pen, 106. + dx, 168., 0.67, 0.3, BISTRE);
    person(pen, 105. + dx, 200., -1.17, 1.01, CINNABAR);
    pen.ground(13., 213., 209., 13., 134);
}

fn book(pen: Pen) {
    let bend = pen.wiggle(0, 140, 8.);
    // An open thread-bound volume viewed from above, with a brush at its foot.
    let left = [(31., 84.), (63., 76.), (91., 78.), (119., 92.), (119., 184.), (88., 171.), (58., 168.), (26., 176.)];
    let right =
        [(119., 92.), (143., 80.), (176., 75.), (207., 82.), (214., 177.), (182., 171.), (146., 173.), (119., 184.)];
    for page in [left, right] {
        for lift in [9., 5.] {
            let p = page.map(|(x, y)| (x, y + lift));
            pen.plane(&p, if lift > 6. { BISTRE } else { STRAW }, 1.22, SOOT);
        }
        pen.plane(&page, RESERVE, 1.39, SOOT);
    }
    pen.stroke((119., 93.), (119., 190.), 1.75, BISTRE);
    for i in 0..6 {
        let y = 103. + i as f32 * 14.3;
        gfx::curve((116., y), (119., y + 4.5), (122., y - 0.7), 0.9, CINNABAR);
    }
    // Draw invented pen marks suggestive of manuscript columns, without text.
    for i in 0..5 {
        let x = 43. + i as f32 * 13.2;
        let top = 94. + (i as f32 - 2.).powi(2) * 1.4;
        for j in 0..7 {
            let n = i * 7 + j;
            let y = top + j as f32 * 8.3;
            let w = 2.3 + pen.n(n, 141) * 3.2;
            pen.path(&[(x - w * 0.45, y), (x + w * 0.55, y - 0.6), (x + w * 0.2, y + 3.1)], 0.79, BISTRE);
            if pen.n(n, 142) > 0.41 {
                line((x, y - 2.), (x - 1.1, y + 4.1), 0.84, BISTRE);
            }
        }
    }
    // A landscape and a figure inside the book give the desk scene a scale cue.
    let peaks = [
        (132., 142.),
        (143., 127.),
        (151., 129.),
        (165., 106. + bend * 0.33),
        (176., 121.),
        (184., 124.),
        (201., 144.),
    ];
    land(&peaks, 149., fade(STRAW, 0.57));
    pen.path(&peaks, 1.3, BISTRE);
    for i in 0..5 {
        let u = i as f32 * 4.1;
        line((169. + u, 117. + u * 0.89), (165. + u, 129. + u * 0.88), 0.7, BISTRE);
    }
    person(pen, 145., 155., 0.44, 0.66, BISTRE);
    pen.stroke((142., 157.), (181., 154.), 0.78, MIST);
    art::rect_line(189., 151., 10., 9., 0.92, CINNABAR);
    pen.path(&[(191., 156.), (195., 154.), (196., 158.)], 0.64, CINNABAR);
    let inkstone = [(33., 202.), (47., 192.), (68., 193.), (78., 200.), (73., 211.), (49., 216.), (32., 211.)];
    pen.plane(&inkstone, BISTRE, 1.39, SOOT);
    gfx::ellipse(52., 202., 13., 4.2, SOOT);
    gfx::curve((43., 202.), (48., 199.), (56., 201.), 0.92, fade(STRAW, 0.72));
    pen.stroke((103., 217.), (193. + bend, 200.), 3.8, SOOT);
    pen.stroke((108., 215.9), (191. + bend, 200.1), 1.51, STRAW);
    pen.plane(&[(109., 215.), (100., 214.), (90., 220.), (101., 220.)], SOOT, 0.76, SOOT);
    pen.stroke((107., 215.7), (111., 215.), 2.5, CINNABAR);
}

fn sky(pen: Pen) {
    let shift = pen.wiggle(0, 150, 8.);
    let moon_x = 183. + shift;
    gfx::circle(moon_x, 65., 12.8, fade(STRAW, 0.84));
    gfx::ring(moon_x, 65., 12.1, 13.1, 175., 486., fade(BISTRE, 0.82));
    gfx::circle(moon_x - 4., 61., 10.4, PAPER);
    let stars = [
        (28., 79.),
        (44., 54.),
        (68., 67.),
        (91., 48.),
        (115., 68.),
        (142., 46.),
        (158., 82.),
        (202., 91.),
        (219., 109.),
        (49., 102.),
        (31., 130.),
        (207., 65.),
    ];
    let stars = stars.map(|(x, y)| {
        let j = x as i32;
        (x + pen.wiggle(j, 151, 3.5), y + pen.wiggle(j, 152, 4.))
    });
    pen.path(&[stars[0], stars[1], stars[2], stars[3], stars[4]], 0.68, fade(MIST, 0.64));
    for (i, (x, y)) in stars.into_iter().enumerate() {
        let r = 1.15 + pen.n(i as i32, 153) * 2.1;
        line((x - r, y), (x + r, y), 0.8, BISTRE);
        line((x, y - r), (x, y + r), 0.8, BISTRE);
        gfx::circle(x, y, 0.91, SOOT);
    }
    pen.cloud(13., 139., 0.94);
    pen.cloud(166., 124., 1.12);
    let horizon = [
        (12., 170.),
        (29., 156.),
        (52., 163.),
        (76., 153.),
        (103., 168.),
        (153., 175.),
        (181., 158.),
        (198., 151.),
        (228., 166.),
    ];
    land(&horizon, 186., fade(MIST, 0.19));
    pen.path(&horizon, 1.15, MIST);
    let platform = [(28., 193.), (66., 181.), (159., 180.), (197., 193.), (192., 211.), (32., 213.)];
    pen.plane(&platform, STRAW, 1.43, SOOT);
    pen.stroke((29., 194.), (196., 193.), 1.28, BISTRE);
    pen.shadow_hatch(38., 197., 149., 12.);
    // An armillary sphere, with engraved bearings on the outer circle.
    let x = 111. + shift * 0.32;
    let y = 130.;
    pen.plane(
        &[(x - 17., 187.), (x - 10., 176.), (x - 4., 167.), (x + 5., 167.), (x + 11., 177.), (x + 18., 187.)],
        BISTRE,
        1.47,
        SOOT,
    );
    pen.stroke((x - 5., 180.), (x + 6., 179.), 0.87, STRAW);
    gfx::circle(x, y, 37., fade(RESERVE, 0.8));
    art::circle_line(x, y, 37., 2.35, SOOT);
    art::circle_line(x, y, 33.2, 0.88, BISTRE);
    for i in 0..20 {
        let theta = i as f32 * std::f32::consts::TAU / 20.;
        let c = theta.cos();
        let s = theta.sin();
        line((x + c * 33.5, y + s * 33.5), (x + c * 35.95, y + s * 35.95), 0.72, BISTRE);
    }
    gfx::transformed(x, y, -26. + shift * 0.2, 1., 1., || {
        gfx::ring(0., 0., 30.8, 32., 0., 360., fade(BISTRE, 0.52));
        gfx::transformed(0., 0., 0., 1., 0.34, || art::circle_line(0., 0., 33., 2.6, CINNABAR));
        gfx::transformed(0., 0., 0., 0.36, 1., || art::circle_line(0., 0., 32., 2.4, BISTRE));
    });
    pen.stroke((x - 32., y + 23.), (x + 32., y - 24.), 1.45, SOOT);
    gfx::circle(x, y, 3.15, CINNABAR);
    person(pen, 163., 192., -0.97, 0.3, CINNABAR);
    person(pen, 180., 205., -0.74, 0.49, BISTRE);
    pen.ground(13., 215., 210., 10., 154);
}

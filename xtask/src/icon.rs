//! The icon of the program: a gear, and in it a swirl of magic. The sign of the original in our own drawing: nothing is taken from its
//! files. It is drawn large, a dot at a time, and made smaller by exact averaging; for the small sizes the swirl is bolder.

use std::f64::consts::{PI, TAU};
use std::fs;
use std::io::Cursor;
use std::path::Path;

use image::{ImageFormat, RgbaImage};

use crate::Done;

/// The sizes Windows asks for.
const SIZES: [usize; 10] = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
/// Up to this one the swirl is bold.
const SMALL: usize = 48;

/// The side of the drawing. The tip of a tooth is at 1 from the middle, which is so many dots.
const SIDE: usize = 1024;
const UNIT: f64 = SIDE as f64 / 2.0 * 0.985;
const DOT: f64 = 1.0 / UNIT;

const TEETH: f64 = 12.0;
/// Where the teeth begin, and the hole.
const ROOT: f64 = 0.785;
const HOLE: f64 = 0.625;

type Colour = [f64; 3];
type Way = [f64; 3];

struct Finish {
    /// The metal, darker and lighter, its stains, and where it is worn along the edges.
    metal: [Colour; 2],
    stain: Colour,
    worn: Colour,
    /// The ring round the hole.
    ring: [Colour; 2],
    shine: f64,
    /// The swirl from its top to its bottom, its veins and its edge.
    swirl: [Colour; 2],
    vein: Colour,
    edge: Colour,
    /// Light behind the swirl; else it is dark there and the swirl glows.
    light: bool,
}

const LIGHT: Finish = Finish {
    metal: [[118.0, 6.0, 14.0], [196.0, 22.0, 26.0]],
    stain: [84.0, 4.0, 12.0],
    worn: [255.0, 176.0, 120.0],
    ring: [[120.0, 72.0, 30.0], [226.0, 172.0, 92.0]],
    shine: 0.62,
    swirl: [[10.0, 38.0, 120.0], [10.0, 160.0, 226.0]],
    vein: [150.0, 236.0, 255.0],
    edge: [6.0, 40.0, 96.0],
    light: true,
};

const GLOW: Finish = Finish {
    swirl: [[16.0, 92.0, 220.0], [40.0, 214.0, 255.0]],
    vein: [226.0, 255.0, 255.0],
    edge: [10.0, 70.0, 180.0],
    light: false,
    ..LIGHT
};

const BRASS: Finish = Finish {
    metal: [[112.0, 74.0, 34.0], [204.0, 154.0, 84.0]],
    stain: [70.0, 44.0, 22.0],
    worn: [255.0, 226.0, 168.0],
    ring: [[90.0, 54.0, 24.0], [232.0, 184.0, 104.0]],
    shine: 0.42,
    ..GLOW
};

/// Writes `crates/app/launcher.ico`, and the large drawing for looking at.
pub fn make(root: &Path, finish: &str) -> Done {
    let finish = match finish {
        "light" => LIGHT,
        "glow" => GLOW,
        "brass" => BRASS,
        other => return Err(format!("{other}: light, glow or brass")),
    };
    let (plain, bold) = std::thread::scope(|scope| {
        let bold = scope.spawn(|| Drawing::new(1.28).painted(&finish));
        (Drawing::new(1.0).painted(&finish), bold.join())
    });
    let bold = bold.map_err(|_| "the drawing broke off")?;
    let mut pictures = vec![];
    for size in SIZES {
        let from = if size <= SMALL { &bold } else { &plain };
        pictures.push((size, png(&smaller(from, size), size)?));
    }
    let file = root.join("crates/app/launcher.ico");
    fs::write(&file, ico(&pictures)).map_err(|e| format!("{}: {e}", file.display()))?;
    let look = root.join("shots/icon.png");
    let large = png(&smaller(&plain, SIDE / 2), SIDE / 2)?;
    fs::create_dir_all(root.join("shots")).map_err(|e| e.to_string())?;
    fs::write(&look, large).map_err(|e| format!("{}: {e}", look.display()))?;
    println!("{}\n{}", file.display(), look.display());
    Ok(())
}

fn ico(pictures: &[(usize, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0, 0, 1, 0];
    out.extend((pictures.len() as u16).to_le_bytes());
    let mut at = 6 + 16 * pictures.len();
    for (size, png) in pictures {
        // 256 is written as 0
        out.extend([*size as u8, *size as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((png.len() as u32).to_le_bytes());
        out.extend((at as u32).to_le_bytes());
        at += png.len();
    }
    out.extend(pictures.iter().flat_map(|(_, png)| png));
    out
}

fn png(rgba: &[u8], size: usize) -> Result<Vec<u8>, String> {
    let picture = RgbaImage::from_raw(size as u32, size as u32, rgba.to_vec());
    let mut out = Cursor::new(vec![]);
    (picture.ok_or("the picture is short")?)
        .write_to(&mut out, ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// The shapes of the gear and the swirl as distances (less than 0 inside), and how high their faces stand.
struct Drawing {
    gear: Vec<f64>,
    gear_height: Vec<f64>,
    swirl: Vec<f64>,
    swirl_height: Vec<f64>,
}

impl Drawing {
    fn new(bold: f64) -> Drawing {
        let discs = discs(bold);
        let mut it = Drawing {
            gear: vec![],
            gear_height: vec![],
            swirl: vec![],
            swirl_height: vec![],
        };
        for (x, y) in dots() {
            let from_hole = x.hypot(y) - HOLE;
            let gear = gear(x, y).max(-from_hole);
            let groove = step(0.035, 0.043, from_hole) - step(0.049, 0.057, from_hole);
            let rough = (noise(x * 9.0, y * 9.0, 5, 3) - 0.5) * 0.007
                + (noise(x * 60.0, y * 60.0, 9, 3) - 0.5) * 0.0011;
            let bevel = step(0.0, 0.045, -gear) * 0.034 + step(0.0, 0.012, -gear) * 0.008;
            let swirl = if from_hole < 0.02 {
                swirl(x, y, &discs)
            } else {
                9.0
            };
            it.gear.push(gear);
            it.gear_height.push(bevel + rough - 0.012 * groove);
            it.swirl.push(swirl);
            it.swirl_height.push(if swirl < 0.0 { 1.0 } else { 0.0 });
        }
        // a drop of water: the shape blurred is high in its middle
        for reach in [16, 14, 12] {
            blur(&mut it.swirl_height, reach, 1);
            blur(&mut it.swirl_height, reach, SIDE);
        }
        for (height, (x, y)) in it.swirl_height.iter_mut().zip(dots()) {
            let bent = noise(x * 4.0, y * 4.0, 31, 3) * 2.0;
            let waves = (noise(x * 5.0 + bent, y * 5.0, 33, 3) - 0.5) * 0.05;
            *height = step(0.25, 1.05, *height) * 0.085 + waves;
        }
        it
    }

    /// The dots of the drawing: the colours multiplied by how much is seen of them, and that.
    fn painted(&self, finish: &Finish) -> Vec<[f64; 4]> {
        (dots().enumerate())
            .map(|(at, (x, y))| {
                let from_hole = x.hypot(y) - HOLE;
                let metal = (0.5 - self.gear[at] / DOT).clamp(0.0, 1.0);
                let inside = (0.5 - from_hole / DOT).clamp(0.0, 1.0);
                let mut colour = [0.0; 3];
                if inside > 0.0 {
                    colour = self.magic(at, x, y, finish);
                }
                if metal > 0.0 {
                    colour = blend(colour, self.metal(at, x, y, finish), metal);
                }
                let seen = metal.max(inside);
                let [r, g, b] = colour.map(|v| v.min(255.0) * seen);
                [r, g, b, 255.0 * seen]
            })
            .collect()
    }

    fn magic(&self, at: usize, x: f64, y: f64, finish: &Finish) -> Colour {
        let (away, down) = (x.hypot(y) / HOLE, step(-HOLE, HOLE, y));
        let cloud = noise(x * 3.0, y * 3.0, 41, 4) - 0.5;
        let far = self.swirl[at];
        let glow = (-far.max(0.0) / 0.045).exp();
        let mut colour = if finish.light {
            let sky = (0.75 - away * 0.45 + cloud * 0.7).clamp(0.0, 1.0);
            let sky = blend([176.0, 204.0, 226.0], [236.0, 240.0, 246.0], sky);
            blend(sky, [70.0, 160.0, 215.0], glow * 0.75)
        } else {
            let night = (1.0 - away + cloud * 0.9).clamp(0.0, 1.0);
            let night = blend([8.0, 16.0, 38.0], [16.0, 40.0, 84.0], night);
            add(night, [20.0, 110.0, 190.0], glow)
        };
        let water = (0.5 - far / DOT).clamp(0.0, 1.0);
        if water > 0.0 {
            let (lit, spark) = light(way(&self.swirl_height, at), 38.0);
            let bent = |x: f64, seed| 2.0 * noise(x * 5.0, y * 5.0, seed, 5);
            let (u, v) = (x * 6.0 + bent(x, 51), y * 6.0 + bent(x + 1.8, 53));
            let wave = noise(u, v, 55, 5);
            let vein = (0.5 + 0.5 * (wave * 26.0).sin()).powi(5) * 0.55 * (0.35 + 0.65 * down);
            let depth = (down * 0.95 + (wave - 0.5) * 0.75).clamp(0.0, 1.0);
            let body = blend(finish.swirl[0], finish.swirl[1], depth);
            let body = blend(body, finish.vein, vein);
            let body = blend(finish.edge, body, step(0.0, 0.028, -far) * 0.8 + 0.2);
            let body = body.map(|v| v * (0.55 + 0.75 * lit));
            colour = blend(colour, add(body, [215.0, 235.0, 255.0], spark), water);
        }
        // the shadow of the gear, deeper at the top left where the light comes from
        let shadow = step(0.0, 0.11, HOLE - (x - 0.028).hypot(y - 0.036));
        let darkest = if finish.light { 0.38 } else { 0.3 };
        colour.map(|v| v * between(darkest, 1.0, shadow))
    }

    fn metal(&self, at: usize, x: f64, y: f64, finish: &Finish) -> Colour {
        let (from_hole, deep) = (x.hypot(y) - HOLE, -self.gear[at]);
        let (lit, spark) = light(way(&self.gear_height, at), 30.0);
        let tone = (noise(x * 5.0, y * 5.0, 61, 5) * 1.5 - 0.25).clamp(0.0, 1.0);
        let fine = noise(x * 22.0, y * 22.0, 67, 4);
        let body = blend(finish.metal[0], finish.metal[1], tone);
        let body = blend(body, finish.stain, step(0.58, 0.78, fine) * 0.4);
        let worn = step(0.38, 0.62, noise(x * 12.0, y * 12.0, 71, 4));
        let body = blend(
            body,
            finish.worn,
            (1.0 - step(0.004, 0.022, deep)) * worn * 0.85,
        );
        let ring = (fine * 1.4 - 0.2).clamp(0.0, 1.0);
        let ring = blend(finish.ring[0], finish.ring[1], ring);
        let on_ring = step(0.0, 0.006, from_hole) * (1.0 - step(0.034, 0.040, from_hole));
        let body = blend(body, ring, on_ring).map(|v| v * (0.3 + lit));
        add(body, [255.0, 225.0, 200.0], spark * finish.shine)
    }
}

/// The middles of the dots, row by row.
fn dots() -> impl Iterator<Item = (f64, f64)> {
    let place = |n: usize| (n as f64 + 0.5 - SIDE as f64 / 2.0) / UNIT;
    (0..SIDE * SIDE).map(move |at| (place(at % SIDE), place(at / SIDE)))
}

fn gear(x: f64, y: f64) -> f64 {
    const ROUND: f64 = 0.02;
    let (r, turn) = (x.hypot(y), TAU / TEETH);
    let angle = x.atan2(-y);
    // as if it were the tooth at the top
    let angle = angle - (angle / turn).round() * turn;
    let (up, aside) = (r * angle.cos(), (r * angle.sin()).abs());
    let half = between(0.148, 0.098, (up - ROOT) / (1.0 - ROOT));
    let side = (aside - half) * 0.975 + ROUND;
    let tip = up - 1.0 + ROUND;
    let tooth = side.max(tip).min(0.0) + side.max(0.0).hypot(tip.max(0.0)) - ROUND;
    joined(r - ROOT, tooth.max(0.5 - up), 0.035)
}

/// The swirl is laid out of discs: an arm along the hole, the same turned by half, and a column between them.
fn discs(bold: f64) -> Vec<Way> {
    let mut discs = vec![];
    for i in 0..=90 {
        let t = f64::from(i) / 90.0;
        let angle = (158.0 * t - 122.0) * PI / 180.0;
        let wide = if t < 0.12 {
            between(0.05, 0.165, (t / 0.12).sqrt())
        } else {
            between(0.165, 0.012, ((t - 0.12) / 0.88).powf(1.05))
        };
        let wide = wide * HOLE * bold;
        let r = between(0.80, 0.865, step(0.0, 1.0, t)) * HOLE * 0.985 - wide * 0.55;
        let (x, y) = (angle.cos() * r, angle.sin() * r);
        discs.extend([[x, y, wide], [-x, -y, wide]]);
    }
    for i in 0..=50 {
        let t = f64::from(i) / 25.0 - 1.0;
        let wide = 0.105 + 0.022 * (t * 8.2).cos() + 0.045 * t * t;
        discs.push([
            0.03 * (t * 3.0).sin() * HOLE,
            t * 0.66 * HOLE,
            wide * HOLE * bold,
        ]);
    }
    discs
}

fn swirl(x: f64, y: f64, discs: &[Way]) -> f64 {
    let uneven = |x: f64, y: f64, seed| (noise(x, y, seed, 3) - 0.5) * 0.10 * HOLE;
    let (u, v) = (x * 7.0, y * 7.0);
    let (x, y) = (x + uneven(u + 3.0, v, 11), y + uneven(u, v + 7.0, 23));
    discs.iter().fold(9.0, |far, [a, b, wide]| {
        let to_disc = (x - a).hypot(y - b) - wide;
        if to_disc < far + 0.03 {
            joined(far, to_disc, 0.012)
        } else {
            far
        }
    })
}

/// The nearer of two shapes, with the corner between them filled.
fn joined(a: f64, b: f64, soft: f64) -> f64 {
    let t = (0.5 + 0.5 * (b - a) / soft).clamp(0.0, 1.0);
    between(b, a, t) - soft * t * (1.0 - t)
}

/// The mean over `reach` dots to each side, along the rows (`next` is 1) or the columns.
fn blur(heights: &mut [f64], reach: usize, next: usize) {
    let other = if next == 1 { SIDE } else { 1 };
    for line in 0..SIDE {
        let at = |i: usize| line * other + i.min(SIDE - 1) * next;
        let old: Vec<f64> = (0..SIDE).map(|i| heights[at(i)]).collect();
        // nothing of the swirl is near the edges, so what lies beyond them is 0
        let mut sum: f64 = old[..reach].iter().sum();
        for i in 0..SIDE {
            sum += old.get(i + reach).unwrap_or(&0.0);
            heights[at(i)] = sum / (2 * reach + 1) as f64;
            sum -= i.checked_sub(reach).map_or(0.0, |gone| old[gone]);
        }
    }
}

/// Where a face looks to.
fn way(heights: &[f64], at: usize) -> Way {
    let (i, j) = (at % SIDE, at / SIDE);
    let slope = |before: usize, after: usize| (heights[before] - heights[after]) * UNIT / 2.0;
    let x = slope(at - usize::from(i > 0), at + usize::from(i + 1 < SIDE));
    let y = slope(
        at - SIDE * usize::from(j > 0),
        at + SIDE * usize::from(j + 1 < SIDE),
    );
    unit([x, y, 1.0])
}

/// How a face is lit from the top left, and how it sparkles.
fn light(face: Way, sharp: f64) -> (f64, f64) {
    let from = unit([-0.5, -0.68, 0.62]);
    let half = unit([from[0], from[1], from[2] + 1.0]);
    let along = |a: Way| (a[0] * face[0] + a[1] * face[1] + a[2] * face[2]).clamp(0.0, 1.0);
    (along(from), along(half).powf(sharp))
}

fn unit(a: Way) -> Way {
    let long = a[0].hypot(a[1]).hypot(a[2]);
    a.map(|v| v / long)
}

fn between(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// From 0 at `a` to 1 at `b`, smoothly.
fn step(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn blend(a: Colour, b: Colour, t: f64) -> Colour {
    [0, 1, 2].map(|i| between(a[i], b[i], t))
}

fn add(a: Colour, b: Colour, much: f64) -> Colour {
    [0, 1, 2].map(|i| a[i] + b[i] * much)
}

/// Clouds from 0 to 1, the same for the same seed.
fn noise(x: f64, y: f64, seed: i32, layers: i32) -> f64 {
    let point = |x: i32, y: i32, seed: i32| {
        let n = (x.wrapping_mul(374_761_393))
            .wrapping_add(y.wrapping_mul(668_265_263))
            .wrapping_add(seed.wrapping_mul(1_274_126_177)) as u32;
        let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
        f64::from(n ^ (n >> 16)) / 4_294_967_296.0
    };
    let (mut sum, mut all, mut much, mut often) = (0.0, 0.0, 0.5, 1.0);
    for layer in 0..layers {
        let (x, y, seed) = (x * often, y * often, seed + layer);
        let (left, top) = (x.floor(), y.floor());
        let (u, v) = (step(0.0, 1.0, x - left), step(0.0, 1.0, y - top));
        let (i, j) = (left as i32, top as i32);
        let row = |j| between(point(i, j, seed), point(i + 1, j, seed), u);
        sum += much * between(row(j), row(j + 1), v);
        all += much;
        much *= 0.5;
        often *= 2.03;
    }
    sum / all
}

/// The drawing as a picture with `size` dots on a side: each is the mean of what it covers, and then a little sharper.
fn smaller(from: &[[f64; 4]], size: usize) -> Vec<u8> {
    let wide = SIDE as f64 / size as f64;
    // which dots of the drawing one of the picture covers, and how much of each
    let covered = |n: usize| {
        let (start, end) = (n as f64 * wide, (n + 1) as f64 * wide);
        let dots = start as usize..(end.ceil() as usize).min(SIDE);
        dots.map(move |i| (i, (end.min(i as f64 + 1.0) - start.max(i as f64)) / wide))
    };
    let mut soft = vec![[0.0; 4]; size * size];
    for (at, dot) in soft.iter_mut().enumerate() {
        for (j, high) in covered(at / size) {
            for (i, long) in covered(at % size) {
                let part = from[j * SIDE + i];
                *dot = [0, 1, 2, 3].map(|c| dot[c] + part[c] * high * long);
            }
        }
    }
    let sharper = match size {
        0..=16 => 0.55,
        17..=SMALL => 0.4,
        _ => 0.15,
    };
    let near = |at: usize, right: isize, down: isize| {
        let (i, j) = ((at % size) as isize + right, (at / size) as isize + down);
        let inside = 0..size as isize;
        if inside.contains(&i) && inside.contains(&j) {
            soft[j as usize * size + i as usize]
        } else {
            [0.0; 4]
        }
    };
    let mut out = Vec::with_capacity(size * size * 4);
    for (at, dot) in soft.iter().enumerate() {
        let round = [
            near(at, -1, 0),
            near(at, 1, 0),
            near(at, 0, -1),
            near(at, 0, 1),
        ];
        let sharp = [0, 1, 2, 3].map(|c| {
            let mean = round.iter().map(|near| near[c]).sum::<f64>() / 4.0;
            (dot[c] + sharper * (dot[c] - mean)).clamp(0.0, 255.0)
        });
        let seen = sharp[3];
        let whole = |c: usize| {
            let colour = if seen > 0.0 {
                sharp[c].min(seen) * 255.0 / seen
            } else {
                0.0
            };
            colour.round() as u8
        };
        out.extend([whole(0), whole(1), whole(2), seen.round() as u8]);
    }
    out
}

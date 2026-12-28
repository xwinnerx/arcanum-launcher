//! The cover of a game: its picture made anew for the very size it stands in, so that it is as sharp as the monitor can show it.

use egui::{Color32, ColorImage, Context, Rect, TextureHandle, TextureOptions, Vec2, pos2, vec2};

/// The picture of a port as it is read from its file.
pub struct Cover {
    whole: ColorImage,
    made: Option<Made>,
}

struct Made {
    size: [usize; 2],
    texture: TextureHandle,
    /// The size asked for last, and since when.
    asked: ([usize; 2], f64),
}

/// A window that is being stretched has a new size every frame: the picture is made anew when it has kept one for so long.
const SETTLED: f64 = 0.12;

impl Cover {
    pub fn new(whole: ColorImage) -> Cover {
        Cover { whole, made: None }
    }

    /// The texture that fills a rectangle of `size` points, and the part of it to show.
    pub fn texture(&mut self, ctx: &Context, name: &str, size: Vec2) -> (egui::TextureId, Rect) {
        let dots = (size * ctx.pixels_per_point()).round();
        let size = [dots.x.max(1.0) as usize, dots.y.max(1.0) as usize];
        let now = ctx.input(|i| i.time);
        if let Some(made) = &mut self.made
            && made.size != size
        {
            if made.asked.0 != size {
                made.asked = (size, now);
            }
            if now - made.asked.1 < SETTLED {
                ctx.request_repaint_after_secs(SETTLED as f32);
                return (made.texture.id(), part(made.size, size));
            }
        }
        if self.made.as_ref().is_none_or(|made| made.size != size) {
            let picture = fitted(&self.whole, size);
            let texture = ctx.load_texture(name, picture, TextureOptions::LINEAR);
            let asked = (size, now);
            self.made = Some(Made {
                size,
                texture,
                asked,
            });
        }
        let made = self.made.as_ref().expect("made above");
        (made.texture.id(), part(made.size, size))
    }
}

/// The middle of a picture of one size that has the shape of another, in shares of it.
fn part(made: [usize; 2], wanted: [usize; 2]) -> Rect {
    let [w, h] = [0, 1].map(|i| wanted[i] as f32 / made[i] as f32);
    let seen = vec2(w, h) / w.max(h);
    Rect::from_center_size(pos2(0.5, 0.5), seen)
}

/// The picture filling `size`, its middle kept and what does not fit cut off on both sides alike. Every dot is a mean of the dots of the
/// picture round its place, in which the nearer count for more.
fn fitted(whole: &ColorImage, size: [usize; 2]) -> ColorImage {
    let [w, h] = whole.resolution().map(|n| n as f32);
    let [to_w, to_h] = size.map(|n| n as f32);
    let scale = (w / to_w).min(h / to_h);
    let seen = vec2(to_w, to_h) * scale;
    let from = (vec2(w, h) - seen) / 2.0;
    let columns = shares(size[0], from.x, scale, whole.width());
    let rows = shares(size[1], from.y, scale, whole.height());

    // first along every row, then down the columns
    let across: Vec<[f32; 3]> = (0..whole.height())
        .flat_map(|y| {
            let row = &whole.pixels()[y * whole.width()..][..whole.width()];
            columns.iter().map(move |share| {
                share.sum(|x| {
                    let dot = row[x];
                    [f32::from(dot.r()), f32::from(dot.g()), f32::from(dot.b())]
                })
            })
        })
        .collect();
    let pixels = (rows.iter())
        .flat_map(|share| {
            let across = &across;
            (0..size[0]).map(move |x| {
                let [r, g, b] = share.sum(|y| across[y * size[0] + x]);
                let whole = |v: f32| v.round().clamp(0.0, 255.0) as u8;
                Color32::from_rgb(whole(r), whole(g), whole(b))
            })
        })
        .collect();
    ColorImage::new(size, pixels)
}

/// The dots of the picture one dot of the screen is made of, and how much of each.
struct Share {
    first: usize,
    weights: Vec<f32>,
}

impl Share {
    fn sum(&self, dot: impl Fn(usize) -> [f32; 3]) -> [f32; 3] {
        let mut sum = [0.0; 3];
        for (i, weight) in self.weights.iter().enumerate() {
            let dot = dot(self.first + i);
            for (sum, dot) in sum.iter_mut().zip(dot) {
                *sum += dot * weight;
            }
        }
        sum
    }
}

fn shares(count: usize, from: f32, scale: f32, len: usize) -> Vec<Share> {
    // a picture smaller than its place is not averaged but spread: two neighbours for a dot
    let reach = scale.max(1.0);
    (0..count)
        .map(|i| {
            let middle = from + (i as f32 + 0.5) * scale;
            let first = (middle - reach - 0.5).ceil().max(0.0) as usize;
            let last = ((middle + reach - 0.5).floor().max(0.0) as usize).min(len - 1);
            let weight = |at: usize| (1.0 - (at as f32 + 0.5 - middle).abs() / reach).max(0.0);
            let first = first.min(last);
            let mut weights: Vec<f32> = (first..=last).map(weight).collect();
            let all: f32 = weights.iter().sum();
            if all > 0.0 {
                weights.iter_mut().for_each(|w| *w /= all);
            } else {
                weights = vec![1.0];
            }
            Share { first, weights }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Left half black, right half white, with a red dot column on each edge.
    fn halves(w: usize, h: usize) -> ColorImage {
        let dot = |x: usize| match x {
            0 => Color32::RED,
            x if x == w - 1 => Color32::RED,
            x if x < w / 2 => Color32::BLACK,
            _ => Color32::WHITE,
        };
        ColorImage::new([w, h], (0..w * h).map(|i| dot(i % w)).collect())
    }

    #[test]
    fn a_picture_of_the_same_shape_is_seen_whole() {
        let small = fitted(&halves(160, 100), [16, 10]);
        assert_eq!(small.resolution(), [16, 10]);
        assert_eq!(small.pixels()[4], Color32::BLACK);
        assert_eq!(small.pixels()[11], Color32::WHITE);
        // the red edge is in the mean of the first dot
        assert!(small.pixels()[0].r() > 0 && small.pixels()[0].g() == 0);
    }

    #[test]
    fn of_a_wider_picture_the_sides_are_cut() {
        let square = fitted(&halves(200, 100), [10, 10]);
        assert_eq!(square.pixels()[0], Color32::BLACK);
        assert_eq!(square.pixels()[9], Color32::WHITE);
    }

    #[test]
    fn a_picture_in_its_own_size_stays_as_it_is() {
        let picture = halves(20, 10);
        assert_eq!(fitted(&picture, [20, 10]).pixels(), picture.pixels());
    }

    #[test]
    fn a_stretched_picture_keeps_its_shape() {
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        assert_eq!(part([400, 200], [400, 200]), whole);
        assert_eq!(part([400, 200], [800, 200]).size(), vec2(1.0, 0.5));
        assert_eq!(part([400, 200], [200, 200]).size(), vec2(0.5, 1.0));
    }

    #[test]
    fn any_size_can_be_asked_for() {
        for size in [[1, 1], [1, 50], [300, 2], [640, 400]] {
            let made = fitted(&halves(40, 25), size);
            assert_eq!(made.resolution(), size);
            assert!(made.pixels().iter().all(|p| p.a() == 255));
        }
    }
}

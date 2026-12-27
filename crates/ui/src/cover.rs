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
}

impl Cover {
    pub fn new(whole: ColorImage) -> Cover {
        Cover { whole, made: None }
    }

    /// The texture that fills a rectangle of `size` points, and the part of it to show (all of it).
    pub fn texture(&mut self, ctx: &Context, name: &str, size: Vec2) -> (egui::TextureId, Rect) {
        let dots = (size * ctx.pixels_per_point()).round();
        let size = [dots.x.max(1.0) as usize, dots.y.max(1.0) as usize];
        if self.made.as_ref().is_none_or(|made| made.size != size) {
            let picture = fitted(&self.whole, size);
            let texture = ctx.load_texture(name, picture, TextureOptions::LINEAR);
            self.made = Some(Made { size, texture });
        }
        let id = self.made.as_ref().expect("made above").texture.id();
        (id, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)))
    }
}

/// The picture filling `size`, its middle kept and what does not fit cut off on both sides alike. Every dot is the mean of the dots
/// of the picture it covers.
fn fitted(whole: &ColorImage, size: [usize; 2]) -> ColorImage {
    let [w, h] = whole.resolution().map(|n| n as f32);
    let [to_w, to_h] = size.map(|n| n as f32);
    let scale = (w / to_w).min(h / to_h);
    let seen = vec2(to_w, to_h) * scale;
    let from = (vec2(w, h) - seen) / 2.0;
    let columns = shares(size[0], from.x, scale, whole.width());
    let rows = shares(size[1], from.y, scale, whole.height());

    // first along the rows that are needed, then down the columns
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
    fn any_size_can_be_asked_for() {
        for size in [[1, 1], [1, 50], [300, 2], [640, 400]] {
            let made = fitted(&halves(40, 25), size);
            assert_eq!(made.resolution(), size);
            assert!(made.pixels().iter().all(|p| p.a() == 255));
        }
    }
}

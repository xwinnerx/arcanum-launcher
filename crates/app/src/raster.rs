//! Draws the shapes of the window by the processor: the frames for checking need neither a window nor the video card.

use std::collections::HashMap;
use std::path::Path;

use egui::epaint::{ClippedPrimitive, ImageData, ImageDelta, Mesh, Primitive, Vertex};
use egui::{Color32, ColorImage, Pos2, TextureId, TexturesDelta};

/// The textures the library has handed over so far.
#[derive(Default)]
pub struct Textures(HashMap<TextureId, ColorImage>);

impl Textures {
    pub fn take(&mut self, mut delta: TexturesDelta) {
        for (id, changes) in std::mem::take(&mut delta.set) {
            for ImageDelta { image, pos, .. } in changes {
                let ImageData::Color(image) = image;
                match (pos, self.0.get_mut(&id)) {
                    (Some(at), Some(whole)) => patch(whole, &image, at),
                    _ => drop(self.0.insert(id, (*image).clone())),
                }
            }
        }
        for id in std::mem::take(&mut delta.free) {
            self.0.remove(&id);
        }
    }
}

fn patch(whole: &mut ColorImage, part: &ColorImage, [left, top]: [usize; 2]) {
    let (wide, part_wide) = (whole.width(), part.width());
    for (y, row) in part.pixels().chunks_exact(part_wide).enumerate() {
        let from = (top + y) * wide + left;
        whole.pixels_mut()[from..from + part_wide].copy_from_slice(row);
    }
}

/// A frame of `size` dots, `scale` of them to a point.
pub fn draw(
    size: [usize; 2],
    scale: f32,
    shapes: &[ClippedPrimitive],
    textures: &Textures,
) -> ColorImage {
    let mut frame = ColorImage::new(size, vec![Color32::BLACK; size[0] * size[1]]);
    for shape in shapes {
        let Primitive::Mesh(mesh) = &shape.primitive else {
            continue;
        };
        let Some(texture) = textures.0.get(&mesh.texture_id) else {
            continue;
        };
        let edge = |v: f32, most: usize| ((v * scale).round().max(0.0) as usize).min(most);
        let clip = [
            edge(shape.clip_rect.left(), size[0]),
            edge(shape.clip_rect.top(), size[1]),
            edge(shape.clip_rect.right(), size[0]),
            edge(shape.clip_rect.bottom(), size[1]),
        ];
        triangles(&mut frame, scale, clip, mesh, texture);
    }
    frame
}

fn triangles(
    frame: &mut ColorImage,
    scale: f32,
    clip: [usize; 4],
    mesh: &Mesh,
    texture: &ColorImage,
) {
    for corners in mesh.indices.as_chunks::<3>().0 {
        let corner = |i: usize| mesh.vertices[corners[i] as usize];
        triangle(
            frame,
            scale,
            clip,
            [corner(0), corner(1), corner(2)],
            texture,
        );
    }
}

fn triangle(
    frame: &mut ColorImage,
    scale: f32,
    [left, top, right, bottom]: [usize; 4],
    corners: [Vertex; 3],
    texture: &ColorImage,
) {
    let [a, mut b, mut c] = corners;
    let area = side(a.pos, b.pos, c.pos);
    if area == 0.0 {
        return;
    }
    if area < 0.0 {
        std::mem::swap(&mut b, &mut c);
    }
    let area = area.abs();
    let least = |f: fn(&Vertex) -> f32| f(&a).min(f(&b)).min(f(&c)) * scale;
    let most = |f: fn(&Vertex) -> f32| f(&a).max(f(&b)).max(f(&c)) * scale;
    let xs = (least(|v| v.pos.x).floor().max(left as f32) as usize)
        ..(most(|v| v.pos.x).ceil().max(0.0) as usize).min(right);
    let ys = (least(|v| v.pos.y).floor().max(top as f32) as usize)
        ..(most(|v| v.pos.y).ceil().max(0.0) as usize).min(bottom);
    let wide = frame.width();
    for y in ys {
        for x in xs.clone() {
            let at = Pos2::new((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
            let (of_a, of_b, of_c) = (
                side(b.pos, c.pos, at),
                side(c.pos, a.pos, at),
                side(a.pos, b.pos, at),
            );
            if !(holds(of_a, b.pos, c.pos)
                && holds(of_b, c.pos, a.pos)
                && holds(of_c, a.pos, b.pos))
            {
                continue;
            }
            let share = [of_a / area, of_b / area, of_c / area];
            let mix =
                |f: fn(&Vertex) -> f32| f(&a) * share[0] + f(&b) * share[1] + f(&c) * share[2];
            let dot = sample(texture, mix(|v| v.uv.x), mix(|v| v.uv.y));
            let tint = [
                mix(|v| f32::from(v.color.r())),
                mix(|v| f32::from(v.color.g())),
                mix(|v| f32::from(v.color.b())),
                mix(|v| f32::from(v.color.a())),
            ];
            let over: [f32; 4] = std::array::from_fn(|i| dot[i] * tint[i] / 255.0);
            let under = &mut frame.pixels_mut()[y * wide + x];
            let rest = 1.0 - over[3] / 255.0;
            let mixed = |over: f32, under: u8| (over + f32::from(under) * rest).round() as u8;
            *under = Color32::from_rgb(
                mixed(over[0], under.r()),
                mixed(over[1], under.g()),
                mixed(over[2], under.b()),
            );
        }
    }
}

/// Twice the area of the triangle, below zero when it is turned the other way.
fn side(a: Pos2, b: Pos2, c: Pos2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// A dot on the very edge belongs to one of the two triangles that share it, not to both.
fn holds(side: f32, from: Pos2, to: Pos2) -> bool {
    side > 0.0 || (side == 0.0 && (to.y < from.y || (to.y == from.y && to.x > from.x)))
}

/// The colour between the four nearest dots of a texture.
fn sample(texture: &ColorImage, u: f32, v: f32) -> [f32; 4] {
    let [w, h] = [texture.width(), texture.height()];
    let (x, y) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
    let (left, top) = (x.floor(), y.floor());
    let dot = |dx: f32, dy: f32| {
        let at = |v: f32, len: usize| v.clamp(0.0, (len - 1) as f32) as usize;
        let dot = texture.pixels()[at(top + dy, h) * w + at(left + dx, w)];
        dot.to_array().map(f32::from)
    };
    let (right, down) = (x - left, y - top);
    let four = [dot(0.0, 0.0), dot(1.0, 0.0), dot(0.0, 1.0), dot(1.0, 1.0)];
    let share = [
        (1.0 - right) * (1.0 - down),
        right * (1.0 - down),
        (1.0 - right) * down,
        right * down,
    ];
    std::array::from_fn(|i| (0..4).map(|n| four[n][i] * share[n]).sum())
}

pub fn write(picture: &ColorImage, file: &Path) -> Result<(), image::ImageError> {
    let (w, h) = (picture.width() as u32, picture.height() as u32);
    let rgb: Vec<u8> = (picture.pixels().iter())
        .flat_map(|dot| [dot.r(), dot.g(), dot.b()])
        .collect();
    image::save_buffer(file, &rgb, w, h, image::ExtendedColorType::Rgb8)
}

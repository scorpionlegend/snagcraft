use egui::{Pos2, Rect, Vec2};

/// Maps between image (pixel) coordinates and screen coordinates.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub origin: Pos2,
    pub scale: f32,
}

impl View {
    pub fn to_screen(&self, p: Pos2) -> Pos2 {
        self.origin + p.to_vec2() * self.scale
    }

    pub fn to_image(&self, p: Pos2) -> Pos2 {
        ((p - self.origin) / self.scale).to_pos2()
    }

    pub fn rect_to_screen(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(r.min), self.to_screen(r.max))
    }

    pub fn len_to_image(&self, v: f32) -> f32 {
        v / self.scale
    }

    pub fn screen_vec_to_image(&self, v: Vec2) -> Vec2 {
        v / self.scale
    }
}

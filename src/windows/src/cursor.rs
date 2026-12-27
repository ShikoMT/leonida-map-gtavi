//! Puntero del estilo GTA, solo sobre el mapa (en menús y ventanas queda la flecha): círculo blanco en cuatro arcos con borde oscuro, hecho como un
//! cursor de verdad de Windows (se mueve aunque el mapa no se esté dibujando).
use winit::event_loop::ActiveEventLoop;
use winit::window::{CursorIcon, CustomCursor, Window};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Icon(CursorIcon),
    Open,
    Closed,
}

#[derive(Default)]
pub struct GtaCursor {
    scale: f64,
    made: Option<(CustomCursor, CustomCursor)>,
    now: Option<Kind>,
}

impl GtaCursor {
    /// Pone el cursor que corresponde; `on` es si está sobre el mapa con el estilo GTA. `icon` es el que pidió la interfaz.
    pub fn apply(&mut self, el: &ActiveEventLoop, win: &Window, on: bool, icon: CursorIcon, over: bool) {
        let kind = match icon {
            _ if !on => Kind::Icon(icon),
            CursorIcon::Default if over => Kind::Closed,
            CursorIcon::Default => Kind::Open,
            CursorIcon::Pointer | CursorIcon::ZoomIn | CursorIcon::ZoomOut | CursorIcon::Grab | CursorIcon::Grabbing => Kind::Closed,
            other => Kind::Icon(other),
        };
        let scale = win.scale_factor();
        if self.made.is_none() || (scale - self.scale).abs() > 0.01 {
            self.scale = scale;
            self.now = None;
            let make = |r: f32| {
                let (px, n) = draw(scale as f32, r);
                CustomCursor::from_rgba(px, n, n, n / 2, n / 2).ok().map(|s| el.create_custom_cursor(s))
            };
            self.made = make(11.0).zip(make(8.0));
        }
        if self.now == Some(kind) {
            return;
        }
        self.now = Some(kind);
        match (kind, &self.made) {
            (Kind::Icon(i), _) => win.set_cursor(i),
            (Kind::Open, Some((c, _))) | (Kind::Closed, Some((_, c))) => win.set_cursor(c.clone()),
            _ => win.set_cursor(CursorIcon::Default),
        }
    }

    /// Alguien más cambió el cursor: la próxima vez se vuelve a poner.
    pub fn forget(&mut self) {
        self.now = None;
    }
}

/// Imagen cuadrada RGBA con los cuatro arcos (cortes en las diagonales).
fn draw(scale: f32, r: f32) -> (Vec<u8>, u16) {
    let n = ((30.0 * scale).ceil() as u32 | 1).max(9);
    let c = n as f32 * 0.5;
    let (r, half, edge, gap) = (r * scale, 1.5 * scale, 1.3 * scale, 2.6 * scale);
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    const S: u32 = 5;
    for y in 0..n {
        for x in 0..n {
            let (mut white, mut dark) = (0u32, 0u32);
            for i in 0..S * S {
                let dx = x as f32 + ((i % S) as f32 + 0.5) / S as f32 - c;
                let dy = y as f32 + ((i / S) as f32 + 0.5) / S as f32 - c;
                // Distancia al anillo y a la diagonal más cercana
                let ring = ((dx * dx + dy * dy).sqrt() - r).abs();
                let diag = (dx.abs() - dy.abs()).abs() * std::f32::consts::FRAC_1_SQRT_2;
                if ring <= half && diag >= gap {
                    white += 1;
                } else if ring <= half + edge && diag >= gap - edge {
                    dark += 1;
                }
            }
            let t = (S * S) as f32;
            let (w, d) = (white as f32 / t, dark as f32 / t * 0.85);
            let a = w + d;
            let v = if a > 0.0 { (w * 255.0 + d * 14.0) / a } else { 0.0 };
            px.extend([v as u8, v as u8, v as u8, (a * 255.0).round() as u8]);
        }
    }
    (px, n as u16)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_ring_is_open_on_the_diagonals() {
        for s in [1.0, 1.25, 1.5, 2.0] {
            let (px, n) = super::draw(s, 11.0);
            let a = |x: f32, y: f32| px[((y as usize) * n as usize + x as usize) * 4 + 3];
            let c = n as f32 * 0.5;
            let r = 11.0 * s;
            assert!(a(c + r, c) > 200 && a(c, c - r) > 200, "los arcos se ven");
            let d = r * std::f32::consts::FRAC_1_SQRT_2;
            assert_eq!(a(c + d, c + d), 0, "la diagonal está abierta");
            assert_eq!(a(c, c), 0, "el centro queda libre");
        }
    }
}

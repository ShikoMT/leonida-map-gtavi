//! Moverse por el menú del estilo GTA con las flechas, WASD y Enter.
//!
//! Cada botón que se dibuja entre `begin` y `end` se anota acá. El elegido se comporta como si
//! tuviera el mouse encima, y Enter lo toca. Al mover el mouse, manda el mouse.

use egui::response::Flags;
use egui::{Rect, Response, Ui};
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Ok,
}

struct Item {
    r: Rect,
    /// Lugar dentro de la lista, sin importar cuánto esté desplazada
    id: [i32; 2],
    list: Option<usize>,
}

struct List {
    body: Rect,
    data: egui::Id,
    off: f32,
    max: f32,
}

#[derive(Default)]
struct Nav {
    zone: String,
    at: Option<[i32; 2]>,
    /// Se está usando el teclado (si no, se resalta lo que toca el mouse)
    keys: bool,
    key: Option<Key>,
    running: bool,
    items: Vec<Item>,
    lists: Vec<List>,
    tries: u8,
}

thread_local!(static NAV: RefCell<Nav> = RefCell::default());

fn with<R>(f: impl FnOnce(&mut Nav) -> R) -> R {
    NAV.with(|n| f(&mut n.borrow_mut()))
}

pub fn press(k: Key) {
    with(|n| {
        n.key = Some(k);
        n.keys = true;
        n.tries = 0;
    });
}

pub fn mouse_moved() -> bool {
    with(|n| std::mem::take(&mut n.keys))
}

pub fn using_keys() -> bool {
    with(|n| n.keys)
}

pub fn take() -> Option<Key> {
    with(|n| n.key.take())
}

pub fn begin(zone: String) {
    with(|n| {
        if n.zone != zone {
            n.zone = zone;
            n.at = None;
        }
        n.running = true;
        n.items.clear();
        n.lists.clear();
    });
}

/// Una lista con desplazamiento: lo que se dibuje recortado a ella se mueve con ella.
pub fn list(body: Rect, data: egui::Id, off: f32, max: f32) {
    with(|n| {
        if n.running {
            n.lists.push(List { body, data, off, max });
        }
    });
}

/// Marca una respuesta como señalada (y tocada, si corresponde).
pub fn force(resp: &mut Response, click: bool) {
    resp.flags |= Flags::HOVERED;
    if click {
        resp.flags |= Flags::FAKE_PRIMARY_CLICKED;
    }
}

pub fn hit(ui: &Ui, resp: &mut Response) {
    if !ui.is_enabled() {
        return;
    }
    with(|n| {
        if !n.running {
            return;
        }
        let clip = ui.clip_rect();
        let list = n.lists.iter().rposition(|l| (l.body.center() - clip.center()).length() < 6.0 && (l.body.width() - clip.width()).abs() < 12.0);
        let off = list.map_or(0.0, |i| n.lists[i].off);
        let id = [resp.rect.min.x.round() as i32, (resp.rect.min.y + off).round() as i32];
        n.items.push(Item { r: resp.rect, id, list });
        if n.keys {
            if n.at.is_some_and(|a| near(a, id)) {
                let ok = n.key == Some(Key::Ok);
                if ok {
                    n.key = None;
                }
                force(resp, ok);
            } else {
                resp.flags.remove(Flags::HOVERED);
            }
        } else if resp.hovered() {
            n.at = Some(id);
        }
    });
}

fn near(a: [i32; 2], b: [i32; 2]) -> bool {
    (a[0] - b[0]).abs() <= 2 && (a[1] - b[1]).abs() <= 2
}

/// Está elegido con el teclado.
pub fn on(resp: &Response) -> bool {
    using_keys() && resp.hovered()
}

/// Cuánto cuesta ir de `f` a `c` para ese lado; `None` si no está para ese lado.
fn cost(f: Rect, c: Rect, k: Key) -> Option<(f32, f32)> {
    let gap = |a0: f32, a1: f32, b0: f32, b1: f32| (b0 - a1).max(a0 - b1).max(0.0);
    let d = c.center() - f.center();
    let gx = gap(f.min.x, f.max.x, c.min.x, c.max.x);
    let gy = gap(f.min.y, f.max.y, c.min.y, c.max.y);
    let (ahead, main, side, off) = match k {
        Key::Down => (d.y, gy, gx, d.x),
        Key::Up => (-d.y, gy, gx, d.x),
        Key::Right => (d.x, gx, gy, d.y),
        Key::Left => (-d.x, gx, gy, d.y),
        Key::Ok => return None,
    };
    (ahead > 4.0).then_some((side, main + ahead * 0.05 + side * 3.0 + off.abs() * 0.1))
}

/// Cierra la zona. Devuelve la tecla si no había nada para ese lado.
pub fn end(ctx: &egui::Context) -> Option<Key> {
    with(|n| {
        n.running = false;
        if !n.keys {
            n.key = None;
            return None;
        }
        let shown = |n: &Nav, i: &Item| i.list.is_none_or(|l| n.lists[l].body.expand(2.0).intersects(i.r));
        let Some(cur) = n.at.and_then(|a| n.items.iter().position(|i| near(a, i.id))) else {
            // Nada elegido: el primero de arriba a la izquierda
            let first = n.items.iter().filter(|i| shown(n, i) && i.r.width() > 60.0).min_by(|a, b| {
                (a.r.min.y * 2.0 + a.r.min.x).total_cmp(&(b.r.min.y * 2.0 + b.r.min.x))
            });
            if let Some(i) = first {
                n.at = Some(i.id);
                ctx.request_repaint();
            }
            let left = n.key.take() == Some(Key::Left);
            return (left && n.at.is_none()).then_some(Key::Left);
        };
        let k = n.key?;
        if k == Key::Ok {
            n.key = None;
            return None;
        }
        let (f, fl) = (n.items[cur].r, n.items[cur].list);
        let vertical = matches!(k, Key::Up | Key::Down);
        let best = n
            .items
            .iter()
            .filter(|i| vertical && i.list == fl || shown(n, i))
            .filter_map(|i| {
                let (side, c) = cost(f, i.r, k)?;
                // Para arriba y abajo se queda en la columna, salvo en la última fila incompleta
                (!vertical || side <= 0.0 || (fl.is_some() && i.list == fl)).then_some((i, c))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| (i.id, i.r, i.list));
        // Si la lista sigue para ese lado, se desplaza antes de saltar afuera de ella
        if let Some(l) = fl.filter(|_| vertical).map(|l| &n.lists[l]) {
            let room = if k == Key::Down { l.max - l.off } else { l.off };
            if best.is_none_or(|b| b.2 != fl) && room > 0.5 && n.tries < 6 {
                let step = (l.body.height() * 0.4).min(room) * if k == Key::Down { 1.0 } else { -1.0 };
                let (data, to) = (l.data, l.off + step);
                ctx.data_mut(|d| d.insert_temp(data, to));
                n.tries += 1;
                ctx.request_repaint();
                return None;
            }
        }
        n.key = None;
        let Some((id, r, list)) = best else {
            return Some(k);
        };
        n.at = Some(id);
        if let Some(l) = list.map(|l| &n.lists[l]) {
            let up = l.body.min.y + 6.0 - r.min.y;
            let down = r.max.y + 6.0 - l.body.max.y;
            let move_by = if up > 0.0 { -up } else { down.max(0.0) };
            if move_by != 0.0 {
                let (data, to) = (l.data, (l.off + move_by).clamp(0.0, l.max));
                ctx.data_mut(|d| d.insert_temp(data, to));
            }
        }
        ctx.request_repaint();
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Id, Order, Sense, pos2, vec2};

    /// Lista de diez filas de 40 en una ventana de 100: hay que bajar para verlas.
    fn frame(ctx: &egui::Context, clicked: &mut Option<usize>) -> Option<Key> {
        let mut out = None;
        let _ = ctx.run(Default::default(), |ctx| {
            begin("prueba".into());
            egui::Area::new(Id::new("a")).order(Order::Middle).fixed_pos(pos2(0.0, 0.0)).show(ctx, |ui| {
                let body = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0));
                let data = Id::new("off");
                let off: f32 = ui.data(|d| d.get_temp(data)).unwrap_or(0.0);
                list(body, data, off, 300.0);
                ui.set_clip_rect(body);
                for i in 0..10 {
                    let r = Rect::from_min_size(pos2(0.0, i as f32 * 40.0 - off), vec2(200.0, 39.0));
                    if r.max.y < 0.0 || r.min.y > 100.0 {
                        continue;
                    }
                    let mut resp = ui.allocate_rect(r, Sense::click());
                    hit(ui, &mut resp);
                    if resp.clicked() {
                        *clicked = Some(i);
                    }
                }
            });
            out = end(ctx);
        });
        out
    }

    #[test]
    fn baja_por_la_lista_y_toca_la_fila() {
        let (ctx, mut hit) = (egui::Context::default(), None);
        frame(&ctx, &mut hit); // egui mide el área en el primer cuadro
        press(Key::Down);
        frame(&ctx, &mut hit); // elige la primera
        for _ in 0..7 {
            press(Key::Down);
            for _ in 0..8 {
                assert_eq!(frame(&ctx, &mut hit), None);
            }
        }
        press(Key::Ok);
        frame(&ctx, &mut hit);
        assert_eq!(hit, Some(7));
        press(Key::Left);
        assert_eq!(frame(&ctx, &mut hit), Some(Key::Left));
    }
}

use serde::Serialize;
use std::collections::VecDeque;

/// Events mirror a desktop gesture. The real pointer stays with Explorer.
#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Packet {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub x: f64,
    pub y: f64,
    pub button: &'static str,
    pub buttons: u8,
    pub click_count: u8,
    pub delta_x: i32,
    pub delta_y: i32,
}
#[derive(Default)]
pub struct Route {
    inside: bool,
    held: bool,
    dragging: bool,
    sent_down: bool,
    queue: VecDeque<Packet>,
}
impl Route {
    pub fn reset(&mut self, held: bool) {
        self.queue.clear();
        self.dragging = self.sent_down;
        self.inside |= self.dragging;
        self.leave();
        self.held = held
    }
    fn leave(&mut self) {
        if !self.inside {
            return;
        }
        self.push("mouseMoved", -1., -1., 0);
        if self.dragging {
            self.dragging = false;
            self.push("mouseReleased", -1., -1., 0)
        }
        self.inside = false;
    }
    fn push(&mut self, kind: &'static str, x: f64, y: f64, delta: i32) {
        let edge = matches!(kind, "mousePressed" | "mouseReleased");
        if kind == "mouseMoved" && self.queue.back().is_some_and(|p| p.kind == kind) {
            self.queue.pop_back();
        }
        self.queue.push_back(Packet {
            kind,
            x,
            y,
            button: if edge || self.dragging && delta == 0 {
                "left"
            } else {
                "none"
            },
            buttons: self.dragging as u8,
            click_count: edge as u8,
            delta_x: 0,
            delta_y: delta,
        })
    }
    pub fn sample(&mut self, over: bool, down: bool, x: i32, y: i32, scale: f64, wheel: i32) {
        let changed = down != self.held;
        self.held = down;
        if !over {
            self.leave();
            return;
        }
        if !self.dragging && ((!changed && down) || (changed && !down)) {
            return;
        }
        let (x, y) = (x as f64 / scale, y as f64 / scale);
        if !self.inside {
            self.inside = true;
            self.push("mouseMoved", x, y, 0);
            if !changed && wheel == 0 {
                return;
            }
        }
        if changed {
            self.dragging = down;
            self.push(
                if down {
                    "mousePressed"
                } else {
                    "mouseReleased"
                },
                x,
                y,
                0,
            )
        } else if wheel == 0 {
            self.push("mouseMoved", x, y, 0)
        }
        if wheel != 0 {
            self.push("mouseWheel", x, y, wheel)
        }
    }
    pub fn take(&mut self) -> Option<Packet> {
        let p = self.queue.pop_front()?;
        match p.kind {
            "mousePressed" => self.sent_down = true,
            "mouseReleased" => self.sent_down = false,
            _ => {}
        }
        Some(p)
    }
}

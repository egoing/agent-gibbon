use super::*;

#[derive(Clone)]
struct Drag {
    origin: (f64, f64),
    initial: Rect,
    moving: bool,
    samples: std::collections::VecDeque<(Instant, f64, f64)>,
}

#[derive(Clone, Default)]
pub(super) struct Indicator {
    pub(super) icon: Option<Rect>,
    drag: Option<Drag>,
    flight: Option<(Instant, Rect, Rect)>,
}

impl Indicator {
    pub(super) fn press(&mut self, x: f64, y: f64, factor: f64) {
        let Some(icon) = self.icon else { return };
        let origin = (icon.x + x * factor, icon.y + y * factor);
        if !icon.contains(origin.0, origin.1) {
            return;
        }
        self.flight = None;
        self.drag = Some(Drag {
            origin,
            initial: icon,
            moving: false,
            samples: [(Instant::now(), origin.0, origin.1)].into(),
        });
    }

    pub(super) fn flying(&self) -> bool {
        self.flight.is_some()
    }

    pub(super) fn tick(&mut self, w: &WebviewWindow, area: Rect) -> Result<bool, String> {
        let scale = w.scale_factor().map_err(err)?;
        let factor = scale / unit(scale);
        let side = 40. * factor;
        let now = Instant::now();
        let first = self.icon.is_none();
        let mut icon = self
            .icon
            .unwrap_or(Rect {
                x: area.x + area.w - side - 12. * factor,
                y: area.y + area.h - side - 12. * factor,
                w: side,
                h: side,
            })
            .clamp(area);
        let previous = self.icon;
        if let Some((start, from, to)) = self.flight {
            let t = (start.elapsed().as_secs_f64() / DURATION).min(1.);
            icon = interpolate(from, to, 1. - (1. - t).powi(3));
            if t >= 1. {
                self.flight = None;
            }
        }
        let (x, y) = pointer(w)?;
        let pressed = crate::monitor_layout::primary_mouse_held();
        if let Some(drag) = self.drag.as_mut() {
            let dx = x - drag.origin.0;
            let dy = y - drag.origin.1;
            drag.moving |= dx.hypot(dy) >= 4. * factor;
            while drag
                .samples
                .front()
                .is_some_and(|(t, _, _)| now.duration_since(*t) > Duration::from_millis(100))
            {
                drag.samples.pop_front();
            }
            if drag.moving {
                icon = Rect {
                    x: drag.initial.x + dx,
                    y: drag.initial.y + dy,
                    ..icon
                }
                .clamp(area);
                if !pressed {
                    if let Some(&(t, a, b)) = drag.samples.front() {
                        let dt = now.duration_since(t).as_secs_f64();
                        let (vx, vy) = (x - a, y - b);
                        if vx.hypot(vy) >= 800. * factor * dt && dt > 0. {
                            let margin = 12. * factor;
                            let edge =
                                |v: f64, other: f64, pos: f64, size: f64, lo: f64, len: f64| {
                                    let far = if v.abs() < other.abs() * 0.2 {
                                        pos + size / 2. >= lo + len / 2.
                                    } else {
                                        v > 0.
                                    };
                                    if far {
                                        lo + len - size - margin
                                    } else {
                                        lo + margin
                                    }
                                };
                            let target = Rect {
                                x: edge(vx, vy, icon.x, icon.w, area.x, area.w),
                                y: edge(vy, vx, icon.y, icon.h, area.y, area.h),
                                ..icon
                            }
                            .clamp(area);
                            self.flight = Some((now, icon, target));
                        }
                    }
                }
            }
            drag.samples.push_back((now, x, y));
            if !pressed {
                let clicked = !drag.moving && icon.contains(x, y);
                self.drag = None;
                if clicked {
                    return Ok(true);
                }
            }
        }
        self.icon = Some(icon);
        if previous.is_none_or(|r| r.x != icon.x || r.y != icon.y) {
            geometry(w, icon, scale)?;
        }
        if first {
            show_frame(w)?;
        }
        Ok(false)
    }
}

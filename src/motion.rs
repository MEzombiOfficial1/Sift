use super::*;
pub fn smooth(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}
pub fn phase(ctx: &Context, id: &str, on: bool, p: &Prefs) -> f32 {
    if p.reduce {
        return if on { 1. } else { 0. };
    }
    smooth(ctx.animate_bool_with_time(Id::new(id), on, 0.22 / p.tempo))
}
#[derive(Clone, Copy, Default)]
struct Wheel {
    remaining: f32,
    velocity: f32,
}
impl Wheel {
    fn step(&mut self, input: f32, dt: f32, tempo: f32) -> f32 {
        if input * self.remaining < 0. {
            *self = Self::default();
        }
        self.remaining += input;
        let old = self.remaining;
        let rate = 29. * tempo.sqrt();
        let dt = dt.clamp(0.001, 0.033);
        let decay = (-rate * dt).exp();
        let slope = self.velocity + rate * old;
        self.remaining = (old + slope * dt) * decay;
        self.velocity = (self.velocity - rate * slope * dt) * decay;
        if self.remaining.abs() < 0.15 {
            *self = Self::default();
        }
        old - self.remaining
    }
}

pub fn scroll(ctx: &Context, page: usize, p: &Prefs) {
    let (delta, dt, direct, cancel) = ctx.input(|i| {
        let precise = i.events.iter().any(|e| {
            matches!(
                e,
                Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    ..
                }
            )
        });
        (
            i.raw_scroll_delta.y,
            i.stable_dt,
            precise || p.reduce,
            i.modifiers.ctrl || i.modifiers.command || i.pointer.any_down() || !i.focused,
        )
    });
    let target = (page, Popup::is_any_open(ctx));
    let (dy, active) = ctx.data_mut(|d| {
        let state = d.get_temp_mut_or_insert_with(Id::new("wheel"), || (target, Wheel::default()));
        if state.0 != target || cancel || direct {
            *state = (target, Wheel::default());
        }
        let dy = if cancel {
            0.
        } else if direct {
            delta
        } else {
            state.1.step(delta, dt, p.tempo)
        };
        (dy, state.1.remaining != 0.)
    });
    ctx.input_mut(|i| i.smooth_scroll_delta.y = dy);
    if active {
        ctx.request_repaint()
    }
}

struct Feedback {
    hover: f32,
    press: f32,
    movement: f32,
}

impl Feedback {
    fn read(ui: &Ui, response: &Response) -> Self {
        let time = ui.style().animation_time;
        let hovered = response.hovered() || response.has_focus();
        let held = response.is_pointer_button_down_on();
        if time <= 0. {
            return Self {
                hover: u8::from(hovered) as f32,
                press: u8::from(held) as f32,
                movement: 0.,
            };
        }
        let hover = smooth(ui.ctx().animate_bool_with_time(
            response.id.with("over"),
            hovered,
            time,
        ));
        let press = ui
            .ctx()
            .animate_bool_with_time(response.id.with("held"), held, time * 0.45);
        let now = ui.input(|i| i.time);
        let key = response.id.with("release");
        let clicked = response.clicked();
        let released = ui.data_mut(|d| {
            if clicked {
                d.insert_temp(key, now)
            }
            d.get_temp::<f64>(key)
        });
        let mut pulse = 0.;
        if let Some(at) = released {
            let t = ((now - at) as f32 / (time * 1.1)).clamp(0., 1.);
            if t < 1. {
                pulse = 1. - smooth(t);
                ui.ctx().request_repaint();
            } else {
                ui.data_mut(|d| d.remove::<f64>(key));
            }
        }
        let press = press.max(pulse);
        Self {
            hover,
            press,
            movement: 2. * press - hover,
        }
    }
    fn highlight(&self, ui: &Ui, rect: Rect) {
        let tint = ui.visuals().selection.stroke.color;
        if self.hover + self.press > 0. {
            let r = self.rect(rect);
            ui.painter().rect_filled(
                r,
                8,
                tint.gamma_multiply(self.hover * 0.14 + self.press * 0.16),
            );
            ui.painter().rect_stroke(
                r,
                8,
                Stroke::new(
                    1_f32,
                    tint.gamma_multiply(self.hover * 0.40 + self.press * 0.4),
                ),
                StrokeKind::Inside,
            );
        }
    }
    fn rect(&self, r: Rect) -> Rect {
        r.shrink2(vec2(self.press * 2., self.press))
            .translate(vec2(0., self.movement))
    }
}
pub trait Animated {
    fn animated(self, ui: &Ui) -> Self;
}
impl Animated for Response {
    fn animated(self, ui: &Ui) -> Self {
        if self.enabled() && ui.is_rect_visible(self.rect) {
            Feedback::read(ui, &self).highlight(ui, self.rect);
        }
        self.on_hover_cursor(CursorIcon::PointingHand)
    }
}

pub fn icon(ui: &mut Ui, glyph: &str, label: &str) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(34., 31.), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    let f = Feedback::read(ui, &response);
    f.highlight(ui, r);
    let color = mix(
        ui.visuals().text_color(),
        ui.visuals().widgets.hovered.fg_stroke.color,
        f.hover,
    );
    ui.painter().text(
        f.rect(r).center(),
        Align2::CENTER_CENTER,
        glyph,
        symbol(13. + f.hover - f.press * 2.),
        color,
    );
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(label)
        .clicked()
}
pub fn action(
    ui: &mut Ui,
    size: Vec2,
    label: &str,
    font: FontId,
    base: Color32,
    ink: Color32,
) -> Response {
    let (r, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    let f = Feedback::read(ui, &response);
    let r = f.rect(r);
    let tint = if ui.visuals().dark_mode {
        Color32::WHITE
    } else {
        Color32::BLACK
    };
    let fill = mix(mix(base, tint, 0.27 * f.hover), ink, 0.19 * f.press);
    let p = ui.painter();
    p.rect_filled(r.expand(2.), 14, base.gamma_multiply(0.18 * f.hover));
    p.rect_filled(r, 12, fill);
    p.text(r.center(), Align2::CENTER_CENTER, label, font, ink);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn entrance(ui: &mut Ui) {
    if ui.style().animation_time <= 0. {
        return;
    }
    let id = ui.id().with("entrance");
    let now = ui.input(|i| i.time);
    let frame = ui.ctx().cumulative_frame_nr();
    let start = ui.data_mut(|d| {
        let (last, began) = d.get_temp::<(u64, f64)>(id).unwrap_or((frame, now));
        let began = if frame > last + 1 { now } else { began };
        d.insert_temp(id, (frame, began));
        began
    });
    let t = smooth(((now - start) as f32 / 0.14).min(1.));
    if t < 1. {
        ui.ctx().request_repaint();
        ui.multiply_opacity(0.35 + 0.65 * t);
        ui.add_space(5. * (1. - t));
    }
}
pub fn toggle(ui: &mut Ui, label: &str, value: &mut bool) -> Response {
    let (r, mut res) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click());
    if res.clicked() {
        *value = !*value;
        res.mark_changed()
    }
    let t = if ui.style().animation_time == 0. {
        if *value { 1. } else { 0. }
    } else {
        smooth(
            ui.ctx()
                .animate_bool_with_time(res.id, *value, ui.style().animation_time),
        )
    };
    let p = ui.painter();
    let fg = ui.visuals().text_color();
    p.text(
        r.left_center() + vec2(6., 0.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.),
        fg,
    );
    let f = Feedback::read(ui, &res);
    let mid = r.right_center() - vec2(25., 0.);
    let accent = ui.visuals().selection.stroke.color;
    p.rect_filled(
        Rect::from_center_size(mid, vec2(38., 21.)),
        11,
        mix(
            mix(ui.visuals().extreme_bg_color, fg, 0.22 + f.hover * 0.12),
            accent,
            t,
        ),
    );
    p.circle_filled(
        mid + vec2(17. * t - 8.5, 0.),
        7. + f.hover - f.press * 1.6,
        mix(fg, ui.visuals().panel_fill, t),
    );
    f.highlight(ui, r);
    res.on_hover_cursor(CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wheel_conserves_distance_at_different_refresh_rates() {
        for hz in [30., 60., 120., 144.] {
            let mut wheel = Wheel::default();
            let first = wheel.step(40., 1. / hz, 1.);
            assert!(first > 0. && first < 12.);
            let mut distance = first;
            for _ in 0..hz as usize {
                let step = wheel.step(0., 1. / hz, 1.);
                assert!(step >= 0.);
                distance += step;
            }
            assert!((distance - 40.).abs() < 0.01);
            assert_eq!(wheel.remaining, 0.);
        }
    }
    #[test]
    fn wheel_reverses_immediately() {
        let mut wheel = Wheel::default();
        for _ in 0..4 {
            wheel.step(40., 0.016, 1.);
        }
        assert!(wheel.step(-40., 0.016, 1.) < 0.);
    }
    #[test]
    fn wheel_eases_but_trackpads_and_reduced_motion_are_direct() {
        let ctx = Context::default();
        let mut p = Prefs::default();
        let sample = |unit: MouseWheelUnit, amount: f32, p: &Prefs| {
            let mut dy = 0.;
            let mut input = RawInput::default();
            if amount != 0. {
                input.events.push(Event::MouseWheel {
                    unit,
                    delta: vec2(0., amount),
                    modifiers: Modifiers::NONE,
                });
            }
            let _ = ctx.run(input, |ctx| {
                scroll(ctx, 1, p);
                dy = ctx.input(|i| i.smooth_scroll_delta.y);
            });
            dy
        };
        let first = sample(MouseWheelUnit::Line, 1., &p);
        assert!(first > 0. && first < 10.);
        assert!(sample(MouseWheelUnit::Line, 0., &p) > first);
        assert_eq!(sample(MouseWheelUnit::Point, -5., &p), -5.);
        assert_eq!(sample(MouseWheelUnit::Point, 0., &p), 0.);
        p.reduce = true;
        assert_eq!(sample(MouseWheelUnit::Line, 1., &p), 40.);
        assert_eq!(sample(MouseWheelUnit::Line, 0., &p), 0.);
    }

    #[test]
    fn short_click_has_visible_release_and_settles() {
        let ctx = Context::default();
        let pos = pos2(24., 24.);
        let frame = |events: Vec<Event>| {
            let mut values = (0., 0.);
            let input = RawInput {
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let (_, r) = ui.allocate_exact_size(vec2(90., 40.), Sense::click());
                    let f = Feedback::read(ui, &r);
                    values = (f.hover, f.press);
                });
            });
            values
        };
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(vec![]);
        frame(vec![Event::PointerMoved(pos)]);
        let hover = frame(vec![]).0;
        assert!(hover > 0. && hover < 1.);
        frame(vec![button(true)]);
        assert_eq!(frame(vec![button(false)]).1, 1.);
        let tail = frame(vec![]).1;
        assert!(tail > 0. && tail < 1.);
        for _ in 0..30 {
            frame(vec![]);
        }
        assert_eq!(frame(vec![]).1, 0.);
    }
}

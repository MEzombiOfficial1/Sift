use super::*;
use motion::{icon as tool, toggle};

fn item(ui: &mut Ui, label: &str) -> bool {
    let clicked = ui
        .add(Button::new(label).frame(false).min_size(vec2(165., 29.)))
        .animated(ui)
        .clicked();
    if clicked {
        ui.close()
    }
    clicked
}

fn title_button(ui: &mut Ui, name: &str, width: f32, c: Colors) -> Response {
    let (r, res) = ui.allocate_exact_size(vec2(width, 31.), Sense::click());
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), name));
    let p = ui.painter();
    let time = ui.style().animation_time;
    let hover = if time == 0. {
        u8::from(res.hovered()) as f32
    } else {
        ui.ctx()
            .animate_bool_with_time(res.id.with("hover"), res.hovered(), time)
    };
    if hover > 0. {
        let fill = if name == "Close" {
            Color32::from_rgb(192, 45, 68)
        } else {
            c.hover
        };
        p.rect_filled(r.shrink(4. * (1. - hover)), 6, fill.gamma_multiply(hover));
    }
    let lift = if time == 0. {
        0.
    } else if res.is_pointer_button_down_on() {
        -1.
    } else {
        hover
    };
    let mid = r.center() - vec2(0., lift);
    let col = if name == "Close" && res.hovered() {
        Color32::WHITE
    } else {
        c.fg
    };
    let stroke = Stroke::new(1.5_f32, col);
    let line = |x, y, a, b| p.line_segment([mid + vec2(x, y), mid + vec2(a, b)], stroke);
    match name {
        "Close" => {
            line(-5., -5., 5., 5.);
            line(5., -5., -5., 5.);
        }
        "Minimize" => {
            line(-5., 0., 5., 0.);
        }
        "Settings" => {
            p.text(mid, Align2::CENTER_CENTER, "\u{e713}", symbol(13.), col);
        }
        _ => {
            p.text(
                mid,
                Align2::CENTER_CENTER,
                name,
                FontId::proportional(14.),
                col,
            );
        }
    }
    res.on_hover_cursor(CursorIcon::PointingHand)
}

fn window_control(ui: &mut Ui, name: &str, c: Colors) -> bool {
    title_button(ui, name, 34., c).on_hover_text(name).clicked()
}

fn title_menu(ui: &mut Ui, name: &str, width: f32, c: Colors, content: impl FnOnce(&mut Ui)) {
    let response = title_button(ui, name, width, c);
    Popup::menu(&response).show(content);
}

impl App {
    fn chrome(&mut self, ui: &mut Ui, c: Colors) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            ui.set_height(34.);
            title_menu(ui, "File", 45., c, |ui| {
                motion::entrance(ui);
                if item(ui, "Clean memory") {
                    self.request(&ctx)
                }
                if item(ui, "Settings") {
                    self.page = 1
                }
                if item(ui, "Exit") {
                    self.exit = true
                }
            });
            title_menu(ui, "View", 56., c, |ui| {
                motion::entrance(ui);
                if item(ui, "Memory") {
                    self.page = 0
                }
                if item(ui, "Cleanup history") {
                    self.page = 2
                }
                if item(ui, "Refresh     F5") {
                    self.next = Instant::now()
                }
                toggle(ui, "Always on top", &mut self.p.top);
                toggle(ui, "Light theme", &mut self.p.light);
            });
            title_menu(ui, "Help", 52., c, |ui| {
                motion::entrance(ui);
                if item(ui, "About Sift") {
                    self.page = 3
                }
                if item(ui, "Check for updates") {
                    self.updater.ask(&ctx);
                    self.page = 1;
                }
                if item(ui, "GitHub") {
                    tray::launch(URL, false);
                }
            });
            let (_, drag) = ui.allocate_exact_size(
                vec2((ui.available_width() - 113.).max(0.), 32.),
                Sense::drag(),
            );
            if drag.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag)
            }
            if window_control(ui, "Settings", c) {
                self.page = if self.page != 1 { 1 } else { 0 }
            }
            if window_control(ui, "Minimize", c) {
                ctx.send_viewport_cmd(if self.p.min_tray && self.tray.added {
                    ViewportCommand::Visible(false)
                } else {
                    ViewportCommand::Minimized(true)
                })
            }
            if window_control(ui, "Close", c) {
                if self.p.close_tray && self.tray.added {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(false))
                } else {
                    self.exit = true
                }
            }
        });
        ui.spacing_mut().item_spacing.x = 7.;
    }
    fn card(&self, ui: &mut Ui, c: Colors, index: usize) {
        let m = self.meters[index];
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 122.), Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 15, c.bg);
        let x = r.left() + 17.;
        let right = r.right() - 17.;
        let y = r.top();
        let percent = m.percent();
        let accent = if index == 0 && percent >= self.p.danger as f32 {
            c.red
        } else {
            c.accent
        };
        let title = ["Physical memory", "Page file", "System working set"][index];
        let glyph = ["\u{e950}", "\u{eda2}", "\u{e9d9}"][index];
        p.text(
            pos2(x, y + 24.),
            Align2::LEFT_CENTER,
            glyph,
            symbol(16.),
            accent,
        );
        p.text(
            pos2(x + 26., y + 24.),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(17.),
            c.fg,
        );
        let ratio = if m.total == 0 {
            "N/A".into()
        } else {
            format!("{percent:.0}%")
        };
        p.text(
            pos2(right, y + 24.),
            Align2::RIGHT_CENTER,
            ratio,
            FontId::proportional(19.),
            accent,
        );
        let bar = Rect::from_min_max(pos2(x, y + 45.), pos2(right, y + 51.));
        p.rect_filled(bar, 3, c.edge);
        let t = if self.p.reduce {
            percent
        } else {
            ui.ctx().animate_value_with_time(
                Id::new(("meter", index)),
                percent,
                0.42 / self.p.tempo,
            )
        };
        if t > 0. {
            p.rect_filled(
                Rect::from_min_size(bar.min, vec2(bar.width() * t / 100., 6.)),
                3,
                accent,
            );
        }
        let labels = if index == 2 {
            ["Current", "Below peak", "Peak"]
        } else {
            ["Used", "Free", "Total"]
        };
        for (i, n) in [m.used, m.free(), m.total].into_iter().enumerate() {
            let (at, align) = [
                (x, Align2::LEFT_CENTER),
                (r.center().x, Align2::CENTER_CENTER),
                (right, Align2::RIGHT_CENTER),
            ][i];
            p.text(
                pos2(at, y + 73.),
                align,
                labels[i],
                FontId::proportional(13.),
                c.dim,
            );
            p.text(
                pos2(at, y + 96.),
                align,
                if m.total > 0 { bytes(n) } else { "N/A".into() },
                FontId::proportional(16.),
                c.fg,
            );
        }
    }
    fn regions(&mut self, ui: &mut Ui) {
        for (i, label) in memory::REGIONS.iter().enumerate() {
            ui.add_enabled_ui(i == 0 || self.admin, |ui| {
                if toggle(ui, label, &mut self.p.regions[i]).changed()
                    && self.p.regions[i]
                    && (i == 2 || i == 3)
                {
                    self.p.regions[5 - i] = false
                }
            });
        }
        if !self.admin {
            ui.weak("System lists require administrator access.");
            if ui.button("Restart as administrator").animated(ui).clicked() {
                if let Ok(path) = std::env::current_exe()
                    && tray::launch(&path.to_string_lossy(), true)
                {
                    self.exit = true
                } else {
                    self.report = "Elevation cancelled".into()
                }
            }
        }
    }
    fn home(&mut self, ui: &mut Ui, c: Colors) {
        for i in 0..3 {
            self.card(ui, c, i)
        }
        let status = if self.updater.ready() {
            "Restart To Update"
        } else if self.updater.busy() {
            &self.updater.message
        } else if self.busy {
            "Cleaning memory..."
        } else if !self.report.is_empty() {
            &self.report
        } else if self.p.threshold || self.p.timed {
            "Automatic cleanup on"
        } else {
            "Automatic cleanup off"
        };
        let label = Label::new(RichText::new(status).size(13.).color(c.dim))
            .truncate()
            .sense(Sense::click());
        if ui
            .add_sized([ui.available_width(), 26.], label)
            .animated(ui)
            .on_hover_text(status)
            .clicked()
        {
            if self.updater.ready() {
                self.updater.restart(ui.ctx())
            } else {
                self.page = if self.log.is_empty() { 1 } else { 2 }
            }
        }
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            let color = if self.p.light {
                Color32::WHITE
            } else {
                Color32::from_rgb(10, 32, 28)
            };
            let text = if self.busy {
                "Cleaning..."
            } else {
                "Clean memory"
            };
            let width = ui.available_width() - 49.;
            if motion::action(
                ui,
                vec2(width, 45.),
                text,
                FontId::proportional(16.),
                c.accent,
                color,
            )
            .clicked()
            {
                self.request(&ctx)
            }
            let arrow =
                motion::action(ui, vec2(46., 45.), "\u{e70d}", symbol(15.), c.accent, color);
            Popup::menu(&arrow)
                .align(RectAlign::TOP_END)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    ui.set_width(290.);
                    motion::entrance(ui);
                    ui.colored_label(c.accent, "Memory regions");
                    self.regions(ui);
                    if item(ui, "More settings") {
                        self.page = 1
                    }
                });
        });
    }
    fn settings(&mut self, ui: &mut Ui, c: Colors) {
        self.updater.controls(ui, &mut self.p.updates);
        if self.updater.ready() && ui.button("Restart To Update").animated(ui).clicked() {
            self.updater.restart(ui.ctx())
        }
        ui.add_space(6.);
        ui.colored_label(c.accent, "Manual cleanup");
        self.regions(ui);
        ui.weak("Purging cached pages can slow apps. Flushing modified pages can cause heavy disk activity.");
        toggle(ui, "Confirm before cleaning", &mut self.p.confirm);
        ui.add_space(6.);
        ui.colored_label(c.accent, "Automatic cleanup");
        ui.weak("Trims background apps only. At least five minutes between runs.");
        toggle(ui, "When RAM usage reaches a limit", &mut self.p.threshold);
        if self.p.threshold {
            ui.add(
                Slider::new(&mut self.p.limit, 50..=99)
                    .suffix("%")
                    .text("RAM limit"),
            )
            .animated(ui);
        }
        toggle(ui, "Clean on a timer", &mut self.p.timed);
        if self.p.timed {
            ui.add(Slider::new(&mut self.p.minutes, 5..=1440).text("Minutes"))
                .animated(ui);
        }
        ui.horizontal(|ui| {
            ui.label("Global shortcut");
            ComboBox::from_id_salt("key")
                .selected_text(if self.p.shortcut == 0 {
                    "Off".into()
                } else {
                    format!("Ctrl + Alt + {}", self.p.shortcut as char)
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.p.shortcut, 0, "Off")
                        .animated(ui);
                    for key in b'A'..=b'Z' {
                        ui.selectable_value(
                            &mut self.p.shortcut,
                            key,
                            format!("Ctrl + Alt + {}", key as char),
                        )
                        .animated(ui);
                    }
                })
                .response
                .animated(ui);
        });
        ui.add_space(6.);
        ui.colored_label(c.accent, "General");
        if toggle(ui, "Start in tray with Windows", &mut self.startup).changed()
            && !tray::set_startup(self.startup)
        {
            self.startup = tray::startup();
            self.report = "Could not update startup".into();
        }
        toggle(ui, "Always on top", &mut self.p.top);
        toggle(ui, "Minimize to tray", &mut self.p.min_tray);
        toggle(ui, "Close to tray", &mut self.p.close_tray);
        toggle(ui, "Show cleanup notifications", &mut self.p.notify);
        ui.add(
            Slider::new(&mut self.p.interval, 1..=10)
                .suffix(" s")
                .text("Refresh interval"),
        )
        .animated(ui);
        ui.add_space(6.);
        ui.colored_label(c.accent, "Tray colors");
        ui.horizontal(|ui| {
            for (i, title) in ["Normal", "Warning", "High"].iter().enumerate() {
                ui.color_edit_button_srgb(&mut self.p.colors[i])
                    .animated(ui);
                ui.label(*title);
            }
        });
        ui.add(
            Slider::new(&mut self.p.warn, 1..=self.p.danger - 1)
                .suffix("%")
                .text("Warning"),
        )
        .animated(ui);
        ui.add(
            Slider::new(&mut self.p.danger, self.p.warn + 1..=100)
                .suffix("%")
                .text("High"),
        )
        .animated(ui);
        ui.add_space(6.);
        ui.colored_label(c.accent, "Appearance");
        toggle(ui, "Light theme", &mut self.p.light);
        toggle(ui, "Reduce motion", &mut self.p.reduce);
        ui.add(
            Slider::new(&mut self.p.tempo, 0.5..=2.)
                .text("Animation speed")
                .step_by(0.1),
        )
        .animated(ui);
        if ui.button("Restore preferences").animated(ui).clicked() {
            self.p = Prefs::default()
        }
    }
    fn page(&mut self, ui: &mut Ui, c: Colors) {
        ui.horizontal(|ui| {
            if tool(ui, "\u{e72b}", "Back") {
                self.page = 0
            }
            ui.label(
                RichText::new(["Memory", "Settings", "Cleanup history", "About Sift"][self.page])
                    .size(19.),
            );
        });
        let page = self.page;
        ScrollArea::vertical().id_salt(page).show(ui, |ui| {
            motion::entrance(ui);
            match page {
                1 => self.settings(ui, c),
                2 => {
                    if self.log.is_empty() {
                        ui.weak("No cleanups in this session.");
                    }
                    for entry in &self.log {
                        ui.label(entry);
                        ui.add_space(6.);
                    }
                    if !self.log.is_empty() && ui.button("Clear history").animated(ui).clicked() {
                        self.log.clear();
                        self.report.clear()
                    }
                }
                3 => {
                    ui.colored_label(
                        c.accent,
                        format!("Sift {}   ·   Windows x64", env!("CARGO_PKG_VERSION")),
                    );
                    ui.label("Monitor RAM, page files and the Windows file cache.");
                    ui.label("Working set usage compares current size with peak size.");
                    ui.label("Page file counts cover all paging files.");
                    ui.label("Reloading pages after a trim can slow apps down.");
                    ui.label("Click the tray number to show or hide Sift.");
                    ui.label("Middle-click to clean. Right-click for more actions.");
                    ui.label("F5 refreshes the counters. Escape returns home.");
                    if ui.button("Source code").animated(ui).clicked() {
                        tray::launch(URL, false);
                    }
                }
                _ => {}
            }
        });
    }
    pub fn update(&mut self, ctx: &Context) {
        let old = self.p.clone();
        let c = Colors::animated(ctx, &self.p);
        self.style(ctx, c);
        motion::scroll(ctx, self.page, &self.p);
        if !self.confirm && ctx.input(|i| i.key_pressed(Key::Escape)) && !Popup::is_any_open(ctx) {
            self.page = 0
        }
        if ctx.input(|i| i.key_pressed(Key::F5)) {
            self.next = Instant::now()
        }
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(c.bar)
                    .inner_margin(Margin::symmetric(12, 7)),
            )
            .show(ctx, |ui| {
                self.chrome(ui, c);
                ui.add_space(4.);
                ui.spacing_mut().item_spacing.y = 9.;
                ui.push_id(self.page, |ui| {
                    if self.page == 0 {
                        self.home(ui, c)
                    } else {
                        self.page(ui, c)
                    }
                });
            });
        if self.confirm {
            let modal = Modal::new(Id::new("confirm")).show(ctx, |ui| {
                ui.set_width(306.);
                motion::entrance(ui);
                ui.heading("Clean memory?");
                for (i, on) in self.p.regions.iter().enumerate() {
                    if *on && (self.admin || i == 0) {
                        ui.colored_label(c.accent, memory::REGIONS[i]);
                    }
                }
                ui.label("Apps may pause while Windows reloads pages.");
                if self.admin {
                    ui.label("System cleanup can cause extra disk activity.");
                }
                ui.horizontal(|ui| {
                    if ui.button("Cancel").animated(ui).clicked() {
                        self.confirm = false
                    }
                    if ui.button("Clean memory").animated(ui).clicked() {
                        self.start(ctx, false)
                    }
                });
            });
            if modal.should_close() {
                self.confirm = false
            }
        }
        if self.p != old {
            if self.p.top != old.top {
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.p.top {
                    WindowLevel::AlwaysOnTop
                } else {
                    WindowLevel::Normal
                }))
            }
            if self.p.shortcut != old.shortcut && !self.tray.shortcut(self.p.shortcut) {
                self.p.shortcut = 0;
                self.report = "Shortcut already in use".into()
            }
            if self.p.save().is_err() {
                self.report = "Could not save settings".into()
            }
            self.next = Instant::now()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(ctx: &Context, app: &mut App, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(398., 537.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.update(ctx));
    }
    fn click(ctx: &Context, app: &mut App, pos: Pos2) {
        frame(ctx, app, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                ctx,
                app,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        frame(ctx, app, vec![]);
    }
    #[test]
    fn title_buttons_lift_and_press_like_gauge() {
        for name in ["Minimize", "Close"] {
            let ctx = Context::default();
            let draw = |events: Vec<Event>| {
                let mut clicked = false;
                let output = ctx.run(
                    RawInput {
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        CentralPanel::default().show(ctx, |ui| {
                            clicked = window_control(ui, name, Colors::new(false));
                        });
                    },
                );
                let y = output
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        epaint::Shape::LineSegment { points, .. } => Some(points[0].y),
                        _ => None,
                    })
                    .unwrap();
                (y, clicked)
            };
            let pos = pos2(24., 24.);
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            let idle = draw(vec![Event::PointerGone]).0;
            draw(vec![Event::PointerMoved(pos)]);
            let rising = draw(vec![]).0;
            assert!(rising < idle && rising > idle - 1.);
            for _ in 0..15 {
                draw(vec![]);
            }
            assert_eq!(draw(vec![]).0, idle - 1.);
            assert_eq!(draw(vec![button(true)]).0, idle + 1.);
            assert!(draw(vec![button(false)]).1);
        }
    }

    #[test]
    fn dashboard_controls() {
        let ctx = Context::default();
        theme::fonts(&ctx);
        let (tx, rx) = mpsc::channel();
        let mut app = App {
            updater: Default::default(),
            p: Prefs::default(),
            meters: [Meter::default(); 3],
            tray: tray::Tray::dummy(),
            next: Instant::now(),
            rx,
            tx,
            last: Instant::now(),
            armed: true,
            busy: false,
            sample: mpsc::sync_channel(1).0,
            admin: false,
            startup: false,
            hidden: false,
            page: 0,
            confirm: false,
            report: String::new(),
            log: Default::default(),
            exit: false,
        };
        for light in [false, true] {
            app.p.light = light;
            frame(&ctx, &mut app, vec![]);
            click(&ctx, &mut app, pos2(34., 24.));
            assert!(Popup::is_any_open(&ctx));
            Popup::close_all(&ctx);
            frame(&ctx, &mut app, vec![]);
            click(&ctx, &mut app, pos2(294., 24.));
            assert_eq!(app.page, 1);
            click(&ctx, &mut app, pos2(30., 67.));
            assert_eq!(app.page, 0);
            click(&ctx, &mut app, pos2(190., 500.));
            assert!(app.confirm && !app.busy);
            app.confirm = false;
            frame(&ctx, &mut app, vec![]);
            click(&ctx, &mut app, pos2(364., 501.));
            assert!(Popup::is_any_open(&ctx));
            Popup::close_all(&ctx);
            frame(&ctx, &mut app, vec![]);
        }
    }
}

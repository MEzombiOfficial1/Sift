use super::*;
impl App {
    pub fn style(&self, ctx: &Context, c: Colors) {
        let mut v = if self.p.light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        v.override_text_color = Some(c.fg);
        v.window_fill = c.bg;
        v.panel_fill = c.bg;
        v.extreme_bg_color = c.bar;
        v.widgets.inactive.bg_fill = c.hover;
        v.widgets.inactive.weak_bg_fill = c.hover;
        v.widgets.hovered.weak_bg_fill = c.hover;
        v.widgets.active.weak_bg_fill = c.hover;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, c.edge);
        v.selection.bg_fill = motion::mix(c.hover, c.accent, 0.22);
        v.selection.stroke = Stroke::new(1_f32, c.accent);
        v.dark_mode = !self.p.light;
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.active,
            &mut v.widgets.hovered,
            &mut v.widgets.open,
        ] {
            w.corner_radius = CornerRadius::same(8);
            w.bg_stroke = Stroke::NONE;
            w.fg_stroke = Stroke::new(1.4_f32, c.fg);
            w.expansion = 0.;
        }
        v.window_stroke = Stroke::new(1_f32, c.edge);
        v.window_corner_radius = CornerRadius::same(15);
        v.menu_corner_radius = CornerRadius::same(12);
        ctx.style_mut(|s| {
            s.visuals = v;
            s.animation_time = if self.p.reduce {
                0.
            } else {
                0.16 / self.p.tempo
            };
            s.spacing.button_padding = vec2(11., 7.);
            s.spacing.item_spacing = vec2(7., 6.);
            s.text_styles
                .insert(TextStyle::Button, FontId::proportional(14.));
            s.text_styles
                .insert(TextStyle::Body, FontId::proportional(14.));
        });
    }
}

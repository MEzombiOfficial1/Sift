use super::*;
#[derive(Clone, Copy)]
pub struct Colors {
    pub bg: Color32,
    pub fg: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub red: Color32,

    pub edge: Color32,
    pub bar: Color32,
    pub hover: Color32,
}
impl Colors {
    pub fn animated(ctx: &Context, p: &Prefs) -> Self {
        let t = motion::phase(ctx, "theme", p.light, p);
        let a = Self::new(false);
        let b = Self::new(true);
        Self {
            bg: motion::mix(a.bg, b.bg, t),
            fg: motion::mix(a.fg, b.fg, t),
            dim: motion::mix(a.dim, b.dim, t),
            accent: motion::mix(a.accent, b.accent, t),
            red: motion::mix(a.red, b.red, t),
            edge: motion::mix(a.edge, b.edge, t),
            bar: motion::mix(a.bar, b.bar, t),
            hover: motion::mix(a.hover, b.hover, t),
        }
    }
    pub fn new(light: bool) -> Self {
        let [bg, fg, dim, accent, red, edge, bar, hover] = if light {
            [
                0xffffffu32,
                0x24212c,
                0x696576,
                0x08765d,
                0xbb2041,
                0xdedce7,
                0xf3f3f5,
                0xe6e4ee,
            ]
        } else {
            [
                0x101113, 0xf1f1f2, 0x929296, 0x73e2bd, 0xff818b, 0x28282a, 0x080809, 0x202022,
            ]
        }
        .map(|x| {
            let [_, r, g, b] = x.to_be_bytes();
            Color32::from_rgb(r, g, b)
        });
        Self {
            bg,
            fg,
            dim,
            accent,
            red,
            edge,
            bar,
            hover,
        }
    }
}
pub fn symbol(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("icons".into()))
}
pub fn fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::path::PathBuf::from(
        std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into()),
    )
    .join("Fonts");
    for (name, family) in [
        ("segoeui.ttf", FontFamily::Proportional),
        ("consola.ttf", FontFamily::Monospace),
        ("segmdl2.ttf", FontFamily::Name("icons".into())),
    ] {
        if let Ok(bytes) = std::fs::read(dir.join(name)) {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, name.into());
        }
    }
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    fonts
        .families
        .entry(FontFamily::Name("icons".into()))
        .or_insert(fallback);
    fonts.font_data.insert(
        "fredoka".into(),
        FontData::from_static(include_bytes!("../assets/FredokaOne-Regular.ttf")).into(),
    );
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "fredoka".into());
    ctx.set_fonts(fonts)
}

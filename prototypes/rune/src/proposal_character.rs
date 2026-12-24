//! Electron's four one-ink Hush puppets, in the original 400 × 250 coordinates.
//! Only live transforms change during playback. No layout or asset decoding per tick.
use crate::{State, dialogs, inline_audio};
use rune::{Color, El, Icon, Live, Tx, el};

#[derive(Default, Clone, Copy)]
enum Scene {
    #[default]
    Inspector,
    Fishing,
    Coffee,
    Bugs,
}

struct Part {
    offset: Live<[f32; 2]>,
    angle: Live<f32>,
    alpha: Live<f32>,
}
impl Default for Part {
    fn default() -> Self {
        Self { offset: Live::new([0.0; 2]), angle: Live::new(0.0), alpha: Live::new(1.0) }
    }
}
impl Part {
    fn bind(&self, layer: El) -> El {
        layer.live_rotation(&self.angle).live_offset(&self.offset).live_opacity(&self.alpha)
    }
    fn pose(&self, scale: f32, x: f32, y: f32, angle: f32, alpha: f32) {
        self.offset.set([x * scale, y * scale]);
        self.angle.set(angle.to_radians());
        self.alpha.set(alpha);
    }
}

#[derive(Default)]
pub(super) struct Character {
    scene: Scene,
    next: Scene,
    paused: bool,
    last: Option<f64>,
    elapsed: f64,
    owl: Part,
    eyes: Part,
    prop: Part,
    extra: Part,
    effect: Part,
    folder: Part,
    steam: [Part; 2],
    z: [Part; 3],
}

// CSS keyframe percentages. Ease independently between adjacent poses.
fn track(p: f32, frames: &[(f32, f32)]) -> f32 {
    let mut prev = frames[0];
    for &(at, value) in &frames[1..] {
        if p <= at {
            let x = ((p - prev.0) / (at - prev.0)).clamp(0.0, 1.0);
            return prev.1 + (value - prev.1) * x * x * (3.0 - 2.0 * x);
        }
        prev = (at, value);
    }
    prev.1
}

impl Character {
    fn mount(&mut self) {
        self.scene = self.next;
        self.next = match self.scene {
            Scene::Inspector => Scene::Fishing,
            Scene::Fishing => Scene::Coffee,
            Scene::Coffee => Scene::Bugs,
            Scene::Bugs => Scene::Inspector,
        };
        self.paused = false;
        self.last = None;
        self.elapsed = 0.0;
        self.sample(false);
    }
    pub(super) fn tick(&mut self, now: f64, reduced: bool, hidden: bool, tx: &mut Tx) {
        if reduced || hidden || self.paused {
            self.last = None;
            if reduced {
                self.sample(true);
            }
            return;
        }
        if let Some(last) = self.last {
            self.elapsed += (now - last).clamp(0.0, 0.1);
        }
        self.last = Some(now);
        self.sample(false);
        tx.wake_after(std::time::Duration::from_millis(33));
    }
    fn sample(&self, reduced: bool) {
        let time = if reduced { 0.0 } else { self.elapsed as f32 };
        let duration = match self.scene {
            Scene::Inspector | Scene::Bugs => 5.0,
            _ => 6.0,
        };
        let p = (time / duration).fract() * 100.0;
        let k = |frames: &[(f32, f32)]| track(p, frames);
        let scale = 0.9;
        let eye = 1.625 * scale;
        match self.scene {
            Scene::Inspector => {
                let lean = k(&[(12., 0.), (25., 1.), (55., 1.), (70., -0.6), (83., -0.6), (100., 0.)]);
                self.owl.pose(scale, 8. * lean.max(0.), 0., 10. * lean, 1.);
                self.eyes.pose(eye, 2. * lean.signum() * lean.abs().sqrt(), lean.max(0.), 0., 1.);
                let a = k(&[(0., -9.), (30., 12.), (52., 12.), (72., -14.), (85., -14.), (100., -9.)]);
                let reach = (a / 12.).max(0.);
                self.prop.pose(scale, 14. * reach, 4. * reach, if reduced { 0. } else { a }, 1.);
                self.extra.pose(
                    scale,
                    if reduced { 184. } else { k(&[(12., 346.), (40., 278.), (63., 202.), (82., 70.), (87., 51.)]) },
                    206.,
                    0.,
                    if reduced { 1. } else { k(&[(12., 0.), (15., 1.), (82., 1.), (87., 0.)]) },
                );
                let pop = if reduced { 0.7 } else { k(&[(58., 0.), (66., 1.), (82., 1.), (91., 0.)]) };
                self.effect.pose(scale, 0., 4. * (1. - pop), 0., pop);
                self.folder.pose(scale, 0., 0., k(&[(31., 0.), (35., -2.), (39., 2.), (43., -2.), (47., 2.), (50., 0.)]), 1.);
            }
            Scene::Fishing => {
                let tug = k(&[(35., -3.), (45., -12.), (60., -12.), (72., 4.), (90., 4.), (100., -3.)]);
                self.owl.pose(scale, (tug + 6.).min(0.), 0., if reduced { 0. } else { tug }, 1.);
                self.eyes.pose(
                    eye,
                    k(&[(35., 1.), (45., 2.), (65., 2.), (78., -1.), (90., -1.), (100., 1.)]),
                    k(&[(35., 1.), (45., -2.), (65., -2.), (78., 0.), (90., 0.), (100., 1.)]),
                    0.,
                    1.,
                );
                self.prop.pose(
                    scale,
                    0.,
                    0.,
                    if reduced { 0. } else { k(&[(30., 6.), (40., -15.), (60., -15.), (70., -10.), (85., -10.), (100., 6.)]) },
                    1.,
                );
                self.extra.pose(
                    scale,
                    k(&[(28., 0.), (45., -15.), (62., -15.), (74., 0.)]),
                    k(&[(28., 45.), (45., -22.), (62., -22.), (74., -12.), (90., 45.)]),
                    k(&[(28., 0.), (45., -12.), (62., -12.), (74., 14.), (90., 0.)]),
                    k(&[(28., 0.), (36., 1.), (74., 1.), (90., 0.)]),
                );
                self.effect.pose(scale, 0., 0., 0., k(&[(0., 0.25), (25., 0.8), (50., 0.25), (75., 0.8), (100., 0.25)]));
            }
            Scene::Coffee => {
                let awake = k(&[(50., 0.), (58., 1.), (81., 1.), (88., 0.)]);
                self.owl.pose(
                    scale,
                    0.,
                    -4. * awake,
                    if reduced { 0. } else { k(&[(0., 4.), (25., 7.), (50., 4.), (64., -6.), (80., -6.), (100., 4.)]) },
                    1.,
                );
                self.eyes.pose(eye, -awake, -awake, 0., awake);
                self.effect.pose(scale, 0., 0., 0., 1. - awake);
                self.prop.pose(scale, 0., 0., (time % 12.).floor() * 30., 1.);
                for (i, part) in self.steam.iter().enumerate() {
                    let f = (time / 3. + i as f32 / 2.).fract();
                    part.pose(scale, 0., 7. - 19. * f, 0., track(f, &[(0., 0.), (0.4, 0.6), (1., 0.)]));
                }
                for (i, part) in self.z.iter().enumerate() {
                    let f = (time / 3. + i as f32 / 3.).fract();
                    part.pose(scale, 7. * f, 6. - 22. * f, 0., track(f, &[(0., 0.), (0.25, 0.6), (0.5, 0.6), (1., 0.)]));
                }
            }
            Scene::Bugs => {
                self.owl.pose(
                    scale,
                    k(&[(15., 0.), (25., 26.), (40., 26.), (53., 10.), (75., 10.), (86., 0.)]),
                    k(&[(15., 0.), (25., -10.), (40., -10.), (53., 0.), (75., 0.), (86., -4.), (100., 0.)]),
                    k(&[(15., 0.), (25., 10.), (40., 10.), (53., -8.), (75., -8.), (86., 0.)]),
                    1.,
                );
                self.eyes.pose(
                    eye,
                    k(&[(42., 2.), (57., 0.), (85., 0.), (100., 2.)]),
                    k(&[(18., -2.), (30., 0.), (42., 0.), (57., -3.), (85., -3.), (100., -2.)]),
                    0.,
                    1.,
                );
                let angle = k(&[(12., -12.), (27., 30.), (37., 30.), (49., -20.), (82., -20.), (100., -12.)]);
                self.prop.pose(scale, angle.max(0.) * 0.4, 0., if reduced { 0. } else { angle }, 1.);
                self.extra.pose(
                    scale,
                    k(&[(10., 292.), (25., 319.), (42., 246.), (57., 145.), (76., 145.), (86., 220.), (100., 292.)]),
                    k(&[(10., 73.), (25., 54.), (42., 34.), (57., 91.), (76., 91.), (86., 44.), (100., 73.)]),
                    k(&[(10., 10.), (25., -15.), (42., -35.), (57., -10.), (76., -10.), (86., 20.), (100., 10.)]),
                    1.,
                );
                self.effect.pose(scale, 0., 0., 0., k(&[(25., 0.), (30., 0.8), (41., 0.8), (48., 0.)]));
            }
        }
    }
}

// Each distinct SVG is a static, cached Rune icon. The painter tints its mask
// from the current palette, including when the theme changes mid-animation.
macro_rules! art {
    ($name:literal,$view:literal,$size:expr,$color:expr,$svg:literal) => {
        rune::icon(
            &Icon {
                name: concat!("proposal-", $name),
                view: $view,
                body: concat!(
                    r#"<g stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" fill="none">"#,
                    $svg,
                    "</g>"
                ),
            },
            $size,
        )
        .color($color)
    };
}

fn bug(color: Color) -> El {
    art!("bug",24.0,21.6,color,r#"<g transform="translate(12 12)"><path d="M-5-3-5-7M5-3 5-7M-5 0-10-3M5 0 10-3M-5 5-10 8M5 5 10 8"/><ellipse rx="6" ry="8"/><path stroke-width="1" d="M0-6V6"/></g>"#).absolute(-10.8,-10.8)
}

fn puppet(s: &State) -> El {
    let c = &s.proposals.empty.character;
    let t = s.preferences.theme();
    let mut layer = el().size(360.0, 225.0).inert().a11y_hidden().child(el().absolute(30.6, 194.4).size(298.8, 1.5).fill(t.rule));
    let (name, x, y) = match c.scene {
        Scene::Inspector => {
            layer = layer
                .child(
                    c.folder.bind(
                        art!(
                            "folder",
                            400.0,
                            360.0,
                            t.subtle,
                            r#"<path d="M224 155V135H250L261 144H314V155M214 156H323L313 205H224ZM244 180H291"/>"#
                        )
                        .absolute(0., 0.)
                        .origin(0.675, 0.5125),
                    ),
                )
                .child(c.extra.bind(bug(t.working)))
                .child(c.effect.bind(rune::text("?").font(dialogs::font(17.)).color(t.subtle).absolute(258., 75.)));
            ("inspector", 78., 69.)
        }
        Scene::Fishing => {
            layer = layer
                .child(
                    art!(
                        "tray",
                        400.0,
                        360.0,
                        t.subtle,
                        r#"<path d="M240 181H328L344 205V218H224V205ZM224 205H257L264 211H303L310 205H344"/>"#
                    )
                    .absolute(0., 0.),
                )
                .child(
                    c.extra.bind(
                        art!(
                            "sock",
                            400.0,
                            360.0,
                            t.muted,
                            r#"<path d="M277 142H296V161Q313 163 309 174Q306 181 292 174L279 168ZM278 149H295"/>"#
                        )
                        .absolute(0., 0.)
                        .origin(0.71, 0.3675),
                    ),
                )
                .child(
                    c.effect.bind(
                        art!(
                            "water",
                            400.0,
                            360.0,
                            t.subtle,
                            r#"<ellipse cx="283" cy="190" rx="20" ry="4"/><ellipse cx="283" cy="190" rx="30" ry="7"/>"#
                        )
                        .absolute(0., 0.),
                    ),
                );
            ("fishing", 48., 73.)
        }
        Scene::Coffee => {
            layer = layer.child(art!("coffee",400.0,360.0,t.subtle,r#"<path d="M222 166H251V193Q237 201 222 193ZM251 170H259Q268 183 251 184"/><circle cx="292" cy="76" r="24"/><path d="M292 76 303 82"/><circle cx="292" cy="76" r="2"/>"#).absolute(0.,0.))
                .child(c.prop.bind(el().absolute(262.,53.).size(1.6,15.4).origin(0.5,1.).fill(t.muted)));
            for (i, part) in c.steam.iter().enumerate() {
                layer = layer.child(
                    part.bind(
                        art!("steam", 44.0, 39.6, t.subtle, r#"<path stroke-width="1.3" d="M20 38Q11 30 21 20Q31 10 21 4"/>"#)
                            .absolute(188. + i as f32 * 11.7, 104.4),
                    ),
                );
            }
            for (i, part) in c.z.iter().enumerate() {
                let n = i as f32;
                layer = layer.child(part.bind(
                    rune::text("z").font(dialogs::font(15. - n * 2.7)).color(t.muted).absolute(167. + n * 19., 79. - n * 18.),
                ));
            }
            ("coffee", 83., 76.)
        }
        Scene::Bugs => {
            layer = layer
                .child(art!("tracks", 400.0, 360.0, t.subtle, r#"<path d="M238 205H316M247 199H306"/>"#).absolute(0., 0.))
                .child(c.extra.bind(bug(t.working)))
                .child(
                    c.effect.bind(
                        art!("miss", 400.0, 360.0, t.warning, r#"<path d="M297 103 308 95M300 114H314M293 92 296 80"/>"#)
                            .absolute(0., 0.),
                    ),
                );
            ("bugs", 69., 73.)
        }
    };
    let mut owl = el().absolute(x,y).size(117.,117.).origin(0.5,0.92)
        .child(art!("hush",80.0,117.,t.ink,r#"<path fill="currentColor" stroke="none" fill-rule="evenodd" d="M8 68C18 62 17 43 22 31Q20 21 23 15Q25 13 33 19Q40 15 47 19Q55 13 57 15Q60 21 58 31C63 43 62 62 72 68Q40 77 8 68ZM24 21C31 19 36 22 39 29C34 24 29 22 24 21ZM56 21C49 19 44 22 41 29C46 24 51 22 56 21ZM37 32a7 7 0 1 0-14 0a7 7 0 1 0 14 0ZM57 32a7 7 0 1 0-14 0a7 7 0 1 0 14 0ZM35 43Q40 41 45 43L41 50Q40 52 39 50Z"/>"#).absolute(0.,0.))
        .child(c.eyes.bind(art!("eyes",80.0,117.,t.ink,r#"<g fill="currentColor" stroke="none"><circle cx="31" cy="33" r="3"/><circle cx="49" cy="33" r="3"/></g>"#).absolute(0.,0.)));
    if matches!(c.scene, Scene::Coffee) {
        owl = owl.child(c.effect.bind(el().absolute(0.,0.).size(117.,117.)
            .child(art!("lids",80.0,117.,t.ink,r#"<g fill="currentColor" stroke="none"><circle cx="30" cy="32" r="8"/><circle cx="50" cy="32" r="8"/></g>"#).absolute(0.,0.))
            .child(art!("sleep",80.0,117.,t.ground,r#"<path stroke-width="1.4" d="M24 32Q30 36 36 32M44 32Q50 36 56 32"/>"#).absolute(0.,0.))));
    }
    layer = layer.key(format!("proposal-scene-{name}")).child(c.owl.bind(owl));
    let front = el().absolute(0., 0.).size(360., 225.);
    let prop = match c.scene {
        Scene::Inspector => front.origin(0.4125,0.68)
            .child(art!("glass",400.0,360.,t.ink,r#"<path stroke-width="9" d="M173 162Q191 172 200 151"/><circle cx="218" cy="133" r="24" stroke-width="3"/><path stroke-width="7" d="M202 151 183 174"/>"#).absolute(0.,0.))
            .child(el().absolute(176.,99.5).size(40.5,40.5).radius(21.).fill(crate::appearance::mix(t.accent,t.ground,0.05)))
            .child(art!("glint",400.0,360.,t.subtle,r#"<path d="M206 125Q212 115 222 120"/>"#).absolute(0.,0.)),
        Scene::Fishing => front.origin(0.3975,0.4)
            .child(art!("rod",400.0,360.,t.ink,r#"<path stroke-width="9" d="M148 160 174 141"/><circle cx="284" cy="144" r="5" fill="currentColor"/>"#).absolute(0.,0.))
            .child(art!("line",400.0,360.,t.muted,r#"<path stroke-width="3" d="M164 158 239 62"/><path stroke-width="1.2" stroke-dasharray="3 3" d="M239 62Q277 85 284 139"/>"#).absolute(0.,0.)),
        Scene::Bugs => front.origin(0.455,0.4025)
            .child(art!("wing",400.0,360.,t.ink,r#"<path stroke-width="9" d="M167 162 194 151"/>"#).absolute(0.,0.))
            .child(art!("net",400.0,360.,t.muted,r#"<path d="M188 168 235 116" stroke-width="3"/><ellipse cx="253" cy="97" rx="29" ry="22" transform="rotate(-24 253 97)" stroke-width="2"/><path stroke-width="1" opacity=".5" d="M230 99 266 109M234 87 278 100M244 78 276 90M240 80 248 114M252 77 262 111M265 78 274 103"/>"#).absolute(0.,0.)),
        Scene::Coffee => return layer,
    };
    layer.child(c.prop.bind(prop))
}

pub(super) fn view(s: &State) -> El {
    let t = s.preferences.theme();
    let paused = s.proposals.empty.character.paused;
    let mut panel = el()
        .key("proposal-character")
        .size(360., 225.)
        .on_mount(|s: &mut State, tx| {
            s.proposals.empty.character.mount();
            tx.request_poll();
        })
        .child(puppet(s));
    if !s.transcript_reduced_motion.get() {
        let label = if paused { "Play character animation" } else { "Pause character animation" };
        panel = panel.child(dialogs::press(
            el().key("proposal-animation")
                .role("button")
                .label(label)
                .help(label)
                .checked(paused)
                .focusable(true)
                .absolute(320., 192.)
                .size(28., 28.)
                .center()
                .radius(7.)
                .border(1., t.rule)
                .fill(t.ground)
                .hover_fill(t.row)
                .focus_ring(2., 2., t.ink)
                .child(inline_audio::icon(if paused { "Play" } else { "Pause" }, 12., t.subtle)),
            |s, _| {
                let c = &mut s.proposals.empty.character;
                c.paused = !c.paused;
                c.last = None;
            },
        ));
    }
    panel
}

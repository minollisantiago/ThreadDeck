//! Standalone study: cargo run --example voice_motion [-- --hush]
//! No dashboard, capture, draft or submission access.
use rune::{App, AppSpec, Color, Cx, El, ElementShader, Image, ImageCache, ImageFilter, ScrollSpec, TextStyle, col, el, row, text};

#[derive(Default)]
struct Study {
    hush: bool,
    sprites: Vec<Image>,
}

trait Palette {
    fn rgb(r: u8, g: u8, b: u8) -> Self;
}
impl Palette for Color {
    fn rgb(r: u8, g: u8, b: u8) -> Self {
        rune::color::hex(&format!("#{r:02x}{g:02x}{b:02x}")).unwrap()
    }
}

const WAVES: [&str; 5] = ["Rose capsules", "Aurora ribbon", "Pixel equalizer", "Silk threads", "Oscilloscope"];
const SCENES: [&str; 5] = ["Monitor · upper left", "Typewriter · toolbar", "Voice to text · footer", "Notebook · upper right", "Caption desk · empty prompt"];

fn label(value: &str, size: f32) -> El {
    text(value).font(TextStyle::new(size, 400.0).lh(size * 1.5)).color(Color::rgb(193,190,205))
}

fn recording(id: usize, animate: bool) -> El {
    let shader = ElementShader::new(include_str!("waves.wgsl")).clock(animate)
        .uniform_f32(id as f32).uniform_f32(if animate { 1.0 } else { 0.0 });
    row().w_full().h(56.0).px(14.0).gap(14.0).center_y().radius(28.0).fill(Color::rgb(45,45,54))
        .child(rune::icon(&rune::Icon{name:"study-trash",view:24.0,body:include_str!("../../assets/attachments/Trash2.svg")},17.0).color(Color::rgb(193,190,205)))
        .child(el().grow(1.0).min_w(0.0).h(44.0).shader(shader))
        .child(label("0:12",11.0).color(Color::rgb(255,151,175)))
        .child(label("Ⅱ",16.0))
        .child(el().size(30.0,30.0).center().radius(15.0).fill(Color::rgb(247,124,157)).child(label("↑",17.0).color(Color::rgb(25,25,30))))
}

fn transcription(s:&Study, id:usize, width:f32) -> El {
    let surface=Color::rgb(34,34,41);
    let mut badge=row().role("status").label("Kimaki transcribing").gap(9.0).h(30.0).center_y().px(8.0).radius(8.0).fill(surface);
    let mut sprite=el().size(48.0,26.0).a11y_hidden();
    if let Some(image)=s.sprites.get(id-1) {sprite=sprite.pixels(image.pixels()).image_filter(ImageFilter::Nearest);}
    badge=badge.child(sprite).child(label("Kimaki transcribing…",11.0).color(Color::rgb(255,188,207)));
    badge=match id {
        1=>badge.absolute(18.0,-15.0),
        2=>badge.absolute((width-205.0)*0.5,61.0),
        3=>badge.pin(None,None,Some(0.0),Some(2.0)),
        4=>badge.pin(None,Some(-15.0),Some(16.0),None).fill(Color::rgb(53,41,51)).border(1.0,Color::rgb(96,66,84)),
        _=>badge.absolute(11.0,11.0),
    };
    let tools=row().w_full().gap(12.0).center_y().child(label("+",17.0))
        .child(label(if width>660.0 {"gpt-6.3-astra  ·  high"}else{""},10.0)).child(el().grow(1.0))
        .child(label("↗",16.0)).child(label("↑",17.0));
    let editor=col().w_full().h(100.0).px(18.0).py(14.0).radius(15.0).border(1.0,Color::rgb(70,70,79)).fill(surface)
        .child(label(if id==5 {""}else{"Ask anything, / for commands and skills, or attach files…"},12.0).w_full().truncate())
        .child(el().grow(1.0)).child(tools);
    col().w_full().h(134.0).child(editor)
        .child(label(if width<440.0 && id==3 {""}else{"Ctrl P · P   expand editor"},10.0).mt(8.0)).child(badge)
}

fn view(s:&Study,cx:&mut Cx<Study>) -> El {
    let width=cx.window_size().0-64.0;
    let mut list=col().w_full().grow(1.0).min_h(0.0).px(32.0).pb(28.0).gap(20.0).scroll(ScrollSpec::default());
    for (i,title) in (if s.hush { SCENES } else { WAVES }).iter().enumerate() {
        let id=i+1;
        let header=format!("{}{id}   {title}",if s.hush {"H"}else{"W"});
        list=list.child(col().w_full().gap(if s.hush {20.0}else{10.0}).child(label(&header,12.0))
            .child(if s.hush {transcription(s,id,width)}else{recording(id,!cx.is_reduced_motion())}));
    }
    let mut nav=row().w_full().px(32.0).py(18.0).gap(12.0);
    for (hush,title) in [(false,"Recording"),(true,"Transcribing")] {
        nav=nav.child(el().key(title).role("button").label(title).focusable(true).checked(s.hush==hush)
            .radius(7.0).px(12.0).py(7.0).fill(Color::rgb(45,45,54)).focus_ring(2.0,2.0,Color::WHITE)
            .child(label(title,12.0).color(if s.hush==hush {Color::rgb(255,134,164)}else{Color::WHITE}))
            .on_press(move|s:&mut Study|s.hush=hush));
    }
    col().w_full().h_full().fill(Color::rgb(25,25,30)).child(nav).child(list)
}

fn main() {
    let mut spec=AppSpec::new("ThreadDeck · Voice motion studies",(820.0,720.0),||Study{hush:std::env::args().any(|a|a=="--hush"),..Default::default()},view);
    spec.min_size=Some((420.0,360.0));
    spec.fonts=&[include_bytes!("../../../../public/fonts/JetBrainsMono-Regular.woff2")];
    spec.families=("JetBrains Mono","JetBrains Mono");
    spec.setup=Some(|s,wake|{
        let cache=ImageCache::new(wake);
        for bytes in [include_bytes!("hush-1.apng") as &[u8],include_bytes!("hush-2.apng"),include_bytes!("hush-3.apng"),include_bytes!("hush-4.apng"),include_bytes!("hush-5.apng")] {
            s.sprites.push(cache.load(bytes));
        }
    });
    App::new(spec).srgb_blend(true).run();
}

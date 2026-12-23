//! Electron's conversation placeholders, sharing the attachment shimmer.
use crate::{State, appearance::{self,Mode}, attachments::preview_icon};
use rune::{El, ElementShader, col, el, row};

pub(crate) fn visible(s:&State)->bool {
    !s.replay_mode && s.thread.is_some() && s.cursor.is_empty() && s.messages.is_empty() && s.busy
}

pub(crate) fn shape(s:&State,reduced:bool,radius:f32)->El {
    let t=s.preferences.theme();
    let (base,highlight)=match s.preferences.mode {
        Mode::Dark => (t.row,appearance::mix(t.subtle,t.surface,0.20)),
        Mode::Light => (appearance::mix(t.subtle,t.ground,0.40),appearance::mix(t.subtle,t.ground,0.28)),
    };
    let animate=s.window_visible && !reduced;
    let shader=ElementShader::new(include_str!("loading/image-preview.wgsl"))
        .clock(animate).uniform_color(base).uniform_color(highlight).uniform_f32(if animate {1.0}else{0.0});
    el().radius(radius).clip_rounded(radius).fill(base)
        .child(el().absolute(0.0,0.0).w_full().h_full().a11y_hidden().shader(shader))
}

pub(crate) fn fraction(child:El,percent:f32)->El {
    // Keep padding and indentation inside the percentage width.
    row().w_full().child(col().w(0.0).min_w(0.0).grow(percent).child(child)).child(el().w(0.0).grow(100.0-percent))
}

pub(super) fn view(s:&State,reduced:bool)->El {
    let t=s.preferences.theme();
    let small=crate::responsive::small(s);
    let (avatar,indent)=if small {(26.0,38.0)}else{(32.0,48.0)};
    let bar=||shape(s,reduced,4.0);
    let lines=|widths:&[f32]|col().w_full().gap(12.0).children(widths.iter().map(|&width|fraction(bar().h(9.0),width)));
    let message=|user:bool,opacity:f32| {
        let identity=row().w_full().center_y().gap(10.0).h(avatar)
            .child(shape(s,reduced,if user {avatar/2.0}else{8.0}).absolute(-indent,0.0).size(avatar,avatar))
            .child(bar().size(78.0,10.0)).child(bar().size(36.0,7.0).ml(8.0).opacity(0.45));
        col().w_full().pl(indent).opacity(if s.preferences.mode==Mode::Light {1.0}else{opacity})
            .child(identity.mb(20.0))
    };
    let code=col().key("loading-code").radius(9.0).border(1.0,t.rule).fill(t.surface).px(18.0).pt(14.0).pb(30.0)
        .child(row().gap(5.0).mb(18.0).children((0..3).map(|_|el().size(4.0,4.0).radius(2.0).fill(t.subtle.alpha(0.35)))))
        .child(col().w_full().gap(12.0).child(fraction(bar().h(9.0),54.0))
            .child(fraction(bar().h(9.0).ml(16.0),73.0)).child(fraction(bar().h(9.0),62.0)));
    let attachments=row().w_full().flex_wrap().items_start().gap(14.0).mt(22.0)
        .child(shape(s,reduced,9.0).key("loading-image").w_full().max_w(260.0).h(132.0).center()
            .child(preview_icon("Image",28.0,t.subtle))
            .child(bar().size(80.0,6.0).absolute(14.0,112.0).opacity(0.5)))
        .child(row().key("loading-file").center_y().w(205.0).gap(12.0).padding(18.0).radius(9.0).border(1.0,t.rule)
            .child(preview_icon("FileText",24.0,t.subtle))
            .child(col().grow(1.0).min_w(0.0).gap(10.0).child(bar().w_full().h(9.0)).child(fraction(bar().h(6.0),48.0))));
    col().key("conversation-loading").role("status").label("Loading conversation · Retrieving messages and attachments…")
        .w_full().max_w(760.0).my(12.0)
        .child(col().w_full().gap(32.0).pb(32.0).a11y_hidden().inert()
            .child(fraction(message(true,1.0).child(lines(&[78.0,49.0])),75.0))
            .child(message(false,0.85).child(lines(&[93.0,100.0,82.0]))
                .child(fraction(code,90.0).my(22.0)).child(lines(&[88.0,56.0])))
            .child(message(false,0.6).child(lines(&[76.0,91.0])).child(attachments)))
}

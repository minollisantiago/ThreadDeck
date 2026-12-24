//! Use the same Evenstar Ember sprites as recovery, search and Local App Preview.
use super::Page;
use crate::{State, dialogs, inline_audio, ui::recovery::{self, Scene}};
use rune::{El, el};

const SCENES: &[Scene] = &[Scene::LostThread, Scene::Fishing, Scene::Sleep, Scene::Watch];

#[derive(Default)]
pub(super) struct Character {
    current: usize,
    next: usize,
    paused: bool,
}

pub(super) fn view(s: &State, page: Page) -> El {
    let t = s.preferences.theme();
    let c = &s.proposals.empty.character;
    let scene = match page {
        Page::Unavailable => Scene::LostSignal,
        Page::Filtered | Page::NoProjects => Scene::LostThread,
        _ => SCENES[c.current],
    };
    let key = match scene {
        Scene::LostThread => "proposal-scene-lost-thread",
        Scene::LostSignal => "proposal-scene-lost-signal",
        Scene::Fishing => "proposal-scene-fishing",
        Scene::Sleep => "proposal-scene-sleep",
        Scene::Watch => "proposal-scene-watch",
    };
    let mut panel = el().key("proposal-character").size(360.0, 192.0).center()
        .on_mount(move |s: &mut State, _| {
            let c = &mut s.proposals.empty.character;
            if page.scan() {
                c.current = c.next;
                c.next = (c.next + 1) % SCENES.len();
            }
            c.paused = false;
        })
        .child(recovery::sprite(s, scene, 320.0, c.paused).key(key).size(320.0, 192.0));
    if !s.transcript_reduced_motion.get() {
        let label = if c.paused { "Play character animation" } else { "Pause character animation" };
        panel = panel.child(dialogs::press(
            el().key("proposal-animation").role("button").label(label).help(label).checked(c.paused)
                .focusable(true).absolute(332.0, 0.0).size(28.0, 28.0).center().radius(7.0)
                .border(1.0, t.rule).fill(t.ground).hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
                .child(inline_audio::icon(if c.paused { "Play" } else { "Pause" }, 12.0, t.subtle)),
            |s, _| {
                let c = &mut s.proposals.empty.character;
                c.paused = !c.paused;
            },
        ));
    }
    panel
}

//! Argothian Treefolk: "Prevent all damage that would be dealt to Argothian Treefolk by artifact sources."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ArgothianTreefolk.ArgothianTreefolkPreventionEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false)
        && ev.target == Some(cx.source)
        && ev.source.is_some_and(|s| game.has_type(s, CardType::Artifact))
}

fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}

//! Seton, Krosan Protector: "Tap an untapped Druid you control: Add {G}."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[
    Handler::mana("SetonKrosanProtector.SetonKrosanProtectorManaEffect", net, produce)
        .filters(&["filter"]),
];

fn net(game: &Game, cx: &ManaCx) -> Mana {
    // Wait: during check playable, return count of untapped Druids you control; otherwise 1 {G}.
    let count = cx.count(game, 0) as u32;
    Mana::of(Color::G, count)
}

fn produce(_game: &mut Game, _d: &mut dyn Decider, _cx: &ManaCx) -> Option<Mana> {
    Some(Mana::of(Color::G, 1))
}

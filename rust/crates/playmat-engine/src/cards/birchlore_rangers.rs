//! Birchlore Rangers: "Tap two untapped Elves you control: Add one mana of any color."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[
    Handler::mana("BirchloreRangers.BirchloreRangersManaEffect", net, produce).filters(&["filter"]),
];

fn net(game: &Game, cx: &ManaCx) -> Mana {
    let pairs = cx.count(game, 0) / 2;
    if pairs == 0 {
        return Mana::default();
    }
    let amount = (pairs * 2) as u32;
    Mana { colored: [amount; 5], ..Mana::default() }
}

fn produce(game: &mut Game, d: &mut dyn Decider, cx: &ManaCx) -> Option<Mana> {
    let c = any_color(game, d, cx.seat, cx.unpaid, 1)?;
    Some(Mana::of(c, 1))
}

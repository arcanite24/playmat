//! Hallowed Haunting: "As long as you control seven or more enchantments, creatures you control have flying and
//! vigilance. Whenever you cast an enchantment spell, create a white Spirit Cleric creature token with \"This creature's
//! power and toughness are each equal to the number of Spirits you control.\""

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("HallowedHaunting.HallowedHauntingCondition", seven_enchantments),
    Handler::value("SpiritClericToken.SpiritClericTokenValue", spirits_you_control),
];

/// `HallowedHauntingCondition`: true when `you` control seven or more active enchantments.
fn seven_enchantments(game: &Game, you: Seat, _: ObjId) -> bool {
    let mut enchantments = 0;
    for id in game.battlefield.iter().copied() {
        let o = game.obj(id);
        if !o.phased_out && o.controller == you && game.has_type(id, CardType::Enchantment) {
            enchantments += 1;
            if enchantments >= 7 {
                return true;
            }
        }
    }
    false
}

/// `SpiritClericTokenValue`: the number of active Spirits `you` control.
fn spirits_you_control(game: &Game, you: Seat, _: ObjId, _: i32) -> i32 {
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_subtype(id, "Spirit")
        })
        .count() as i32
}

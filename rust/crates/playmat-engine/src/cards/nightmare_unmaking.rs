//! Nightmare Unmaking: "Choose one --
//! * Exile each creature with power greater than the number of cards in your hand.
//! * Exile each creature with power less than the number of cards in your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NightmareUnmaking.NightmareUnmakingEffect", apply)];

/// Exiles each creature whose power is less than (when `cx.args[0]` is `"true"`) or greater than the number of cards
/// in the controller's hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let less_than = cx.args.first().map(|a| a.trim()) == Some("true");
    let hand = game.player(you).hand.len() as i32;
    let doomed: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            if !game.has_type(o, CardType::Creature) {
                return false;
            }
            let power = game.power_toughness(o).0;
            if less_than { power < hand } else { power > hand }
        })
        .collect();
    for o in doomed {
        game.move_to(o, Zone::Exile);
    }
    Some(())
}

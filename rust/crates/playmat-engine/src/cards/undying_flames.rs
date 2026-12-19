//! Undying Flames: "Exile cards from the top of your library until you exile a nonland card. Undying Flames deals
//! damage to any target equal to that card's mana value. Epic"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UndyingFlames.UndyingFlamesEffect", apply)];

/// Exiles cards from the top of the controller's library until a nonland card is exiled, then deals damage equal
/// to that card's mana value to the first legal target.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    while let Some(&card) = game.player(you).library.first() {
        game.move_to(card, Zone::Exile);
        if !game.has_type(card, CardType::Land) {
            let mv = game.obj(card).def.mana_value() as i32;
            if let Some(target) = cx.target(0) {
                deal_damage(game, cx.source_id(), target, mv, false);
            }
            break;
        }
    }
    Some(())
}

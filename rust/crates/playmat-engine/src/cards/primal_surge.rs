//! Primal Surge: "Exile the top card of your library. If it's a permanent card, you may put it onto the battlefield.
//! If you do, repeat this process."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PrimalSurge.PrimalSurgeEffect", apply)];

/// Exiles the top card of the controller's library and repeats while permanent cards are put onto the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    while let Some(&card) = game.player(you).library.first() {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone != Zone::Exile {
            break;
        }
        if game.obj(card).def.is_permanent_card() {
            let name = game.obj(card).name();
            if choose_use(game, d, you, &format!("Put {name} onto the battlefield?"))? {
                enter_battlefield(game, d, card, you, false);
                continue;
            }
        }
        break;
    }
    Some(())
}

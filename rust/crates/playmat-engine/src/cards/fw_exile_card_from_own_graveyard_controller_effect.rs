//! `ExileCardFromOwnGraveyardControllerEffect(amount)`: "exile N card(s) from your graveyard"
//! (Bloodcurdler, False Memories).

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ExileCardFromOwnGraveyardControllerEffect", apply).args(&["int"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = cx.arg_int(0).unwrap_or(0).max(0) as usize;
    let gy: Vec<ObjId> = game.player(you).graveyard.clone();
    if gy.is_empty() || amount == 0 {
        return Some(());
    }
    let count = amount.min(gy.len());
    let chosen = choose_cards(game, d, you, &gy, &gy, count, count, "exile")?;
    for card in chosen {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Exile);
        }
    }
    Some(())
}

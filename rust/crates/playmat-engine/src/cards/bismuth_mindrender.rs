//! Bismuth Mindrender: "Whenever Bismuth Mindrender deals combat damage to a player, that player exiles cards from the
//! top of their library until they exile a nonland card. You may cast that card by paying life equal to the spell's
//! mana value rather than paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BismuthMindrender.BismuthMindrenderEffect", apply)];

/// Exiles cards from the top of the damaged player's library until a nonland card is exiled, then offers to cast it
/// by paying life equal to its mana value instead of its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let mut to_cast = None;
    while let Some(card) = game.player(target_player).library.first().copied() {
        game.move_to(card, Zone::Exile);
        if !game.has_type(card, CardType::Land) {
            to_cast = Some(card);
            break;
        }
    }
    let Some(card) = to_cast else { return Some(()) };
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let msg = format!("Cast spell by paying life instead of mana ({})?", game.obj(card).name());
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let mv = game.obj(card).def.mana_value() as i32;
    let orig_def = game.obj(card).def.clone();
    let mut alt_def = (*orig_def).clone();
    alt_def.spell.costs.insert(0, CostDef::PayLifeCost { amount: mv });
    game.obj_mut(card).def = Arc::new(alt_def);
    let cast = cast_allowed_with(game, d, you, card, true);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).def = orig_def;
    } else if cast && game.obj(card).zone == Zone::Stack {
        let mut restored = (*game.obj(card).def).clone();
        if matches!(restored.spell.costs.first(), Some(CostDef::PayLifeCost { amount }) if *amount == mv) {
            restored.spell.costs.remove(0);
            game.obj_mut(card).def = Arc::new(restored);
        }
    }
    if d.stopped() {
        return None;
    }
    Some(())
}

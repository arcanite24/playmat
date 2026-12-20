//! Industrial Advancement: "At the beginning of your end step, you may sacrifice a creature. If you do, look at the
//! top X cards of your library, where X is that creature's mana value. You may put a creature card from among them
//! onto the battlefield. Put the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IndustrialAdvancement.IndustrialAdvancementEffect", apply)];

/// Optionally sacrifices a creature, then looks at the top X cards of the controller's library (X = its mana value),
/// optionally puts a creature card onto the battlefield, and puts the rest on the bottom in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    let rule = item_rule(game, cx.item);
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == ctrl && game.has_type(id, CardType::Creature))
        .collect();
    let sac_chosen = choose_cards(game, d, ctrl, &creatures, &creatures, 0, 1, &rule)?;
    let Some(perm) = sac_chosen.first().copied() else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield || game.obj(perm).phased_out {
        return Some(());
    }
    let mv = game.obj(perm).def.mana_value() as usize;
    sacrifice(game, perm);
    let cards: Vec<ObjId> = game.player(ctrl).library.iter().take(mv).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let matching: Vec<ObjId> = cards.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    let picked = choose_cards(game, d, ctrl, &cards, &matching, 0, 1, &rule)?;
    if let Some(&card) = picked.first() {
        if game.obj(card).zone == Zone::Library {
            enter_battlefield(game, d, card, ctrl, false);
        }
    }
    let rest: Vec<ObjId> = cards.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !rest.is_empty() {
        put_on_library(game, d, ctrl, &rest, false, false);
    }
    Some(())
}

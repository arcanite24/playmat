//! Contractual Safeguard: "Addendum: If you cast this spell during your main phase, put a shield counter on a
//! creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ContractualSafeguard.ContractualSafeguardFirstEffect", apply)];

/// During your main phase, chooses a creature you control (untargeted) and puts a shield counter on it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !game.condition_holds(Some(&crate::card::Condition::MyMainPhase), you, cx.source_id()) {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards_rounds(game, d, you, &creatures, 1, 1)?;
    if let Some(&target) = chosen.first() {
        if game.obj(target).zone == Zone::Battlefield {
            put_counters(game, target, "shield", 1, you);
        }
    }
    Some(())
}

//! Jangling Automaton: "Whenever Jangling Automaton attacks, untap all creatures defending player controls."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("JanglingAutomaton.JanglingAutomatonEffect", apply)];

/// Untaps every creature controlled by the defending player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(defender) = cx.player(0).or(game.obj(cx.source_id()).attacking) else {
        return Some(());
    };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == defender && game.has_type(p, CardType::Creature))
        .collect();
    for p in creatures {
        untap_permanent(game, p);
    }
    Some(())
}

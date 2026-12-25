//! Splinter & Leo, Father & Son: "When Splinter & Leo enter, choose one or both. Each mode must target a different
//! player. - Target player creates a 2/2 red Mutant creature token. - Put a +1/+1 counter on each other creature
//! target player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "SplinterAndLeoFatherAndSon.SplinterAndLeoFatherAndSonEffect",
    apply,
)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else {
        return Some(());
    };
    let src = cx.source_id();
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| id != src && game.obj(id).controller == p && game.has_type(id, CardType::Creature))
        .collect();
    for id in creatures {
        add_counters_by(game, id, "+1/+1", 1, Some(you));
    }
    Some(())
}

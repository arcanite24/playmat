//! Misfortune: "An opponent chooses one - You put a +1/+1 counter on each creature you control and gain 4 life. -
//! You put a -1/-1 counter on each creature that player controls and Misfortune deals 4 damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Misfortune.MisfortuneEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opp = cx.player(0).unwrap_or_else(|| game.opponent(you));
    if game.player(opp).lost {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == opp && game.has_type(id, CardType::Creature))
        .collect();
    for id in creatures {
        add_counters_by(game, id, "-1/-1", 1, Some(you));
    }
    deal_damage(game, cx.source_id(), Target::Player(opp), 4, false);
    Some(())
}

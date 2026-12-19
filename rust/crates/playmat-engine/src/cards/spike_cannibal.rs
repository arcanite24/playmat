//! Spike Cannibal: "When Spike Cannibal enters, move all +1/+1 counters from all creatures onto it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpikeCannibal.SpikeCannibalEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let mut removed = 0i32;
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| id != src && game.has_type(id, CardType::Creature))
        .collect();
    for id in creatures {
        let count = game.obj(id).counter("+1/+1");
        if count > 0 {
            game.obj_mut(id).counters.retain(|(k, _)| k != "+1/+1");
            removed += count;
        }
    }
    if removed > 0 {
        add_counters_by(game, src, "+1/+1", removed, Some(you));
    }
    Some(())
}

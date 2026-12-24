//! Total War: "Whenever a player attacks with one or more creatures, destroy all untapped non-Wall creatures that
//! player controls that didn't attack, except for creatures the player hasn't controlled continuously since the
//! beginning of the turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TotalWar.TotalWarTriggeredAbility",
        "new AureliaTheLawAboveTriggeredAbility(new TotalWarDestroyEffect(), 1)",
        any_batch,
    ),
    Handler::effect("TotalWar.TotalWarDestroyEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let Some(active) = game.active else {
        return Some(());
    };
    let in_combat: Vec<ObjId> = game
        .combat
        .as_ref()
        .map(|c| {
            c.groups
                .iter()
                .flat_map(|g| g.attackers.iter().map(|&(a, _)| a))
                .collect()
        })
        .unwrap_or_default();
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            if o.phased_out
                || o.controller != active
                || !game.has_type(id, CardType::Creature)
                || o.tapped
                || game.has_subtype(id, "Wall")
                || o.sick
            {
                return false;
            }
            if !in_combat.is_empty() {
                !in_combat.contains(&id)
            } else {
                !game.attacked_this_turn.contains(&(id, o.zcc))
            }
        })
        .collect();
    for id in candidates {
        if game.obj(id).zone == Zone::Battlefield {
            destroy(game, id);
        }
    }
    Some(())
}

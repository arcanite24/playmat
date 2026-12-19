//! Last-Ditch Effort: "Sacrifice any number of creatures. Last-Ditch Effort deals that much damage to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LastDitchEffort.LastDitchEffortEffect", apply)];

/// Lets the controller sacrifice any number of creatures they control, then deals that much damage to any target.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let pool: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == you && !o.phased_out && game.has_type(p, CardType::Creature)
        })
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &pool, &pool, 0, usize::MAX, &rule)?;
    let mut sacrificed = 0;
    for id in chosen {
        if game.obj(id).zone == Zone::Battlefield {
            sacrifice(game, id);
            if game.obj(id).zone != Zone::Battlefield {
                sacrificed += 1;
            }
        }
    }
    if sacrificed > 0 {
        if let Some(target) = cx.target(0) {
            deal_damage(game, cx.source_id(), target, sacrificed, false);
        }
    }
    Some(())
}

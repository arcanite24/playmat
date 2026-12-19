//! Sin, Unending Cataclysm: "As Sin enters, remove all counters from any number of artifacts, creatures, and
//! enchantments. Sin enters with X +1/+1 counters on it, where X is twice the number of counters removed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SinUnendingCataclysm.SinUnendingCataclysmEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            (game.has_type(id, CardType::Artifact)
                || game.has_type(id, CardType::Creature)
                || game.has_type(id, CardType::Enchantment))
                && game.obj(id).counters.iter().any(|(_, v)| *v > 0)
        })
        .collect();
    let chosen = choose_cards(game, d, you, &candidates, &candidates, 0, usize::MAX, "")?;
    let mut removed = 0i32;
    for id in chosen {
        if game.obj(id).zone != Zone::Battlefield {
            continue;
        }
        let total: i32 = game.obj(id).counters.iter().map(|(_, v)| (*v).max(0)).sum();
        if total > 0 {
            removed += total;
            game.obj_mut(id).counters.clear();
        }
    }
    if removed > 0 {
        add_entering_counters_by(game, cx.source_id(), "+1/+1", 2 * removed, Some(you));
    }
    Some(())
}

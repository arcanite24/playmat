//! Sewers of Estark: "Choose target creature. If it's attacking, it can't be blocked this turn.
//! If it's blocking, prevent all combat damage that would be dealt this combat by it and each
//! creature it's blocking."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SewersOfEstark.SewersOfEstarkEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    if game.obj(creature).attacking.is_some() {
        grant(game, creature, &AbilityDef::CantBeBlockedSourceAbility);
        return Some(());
    }
    if !game.obj(creature).blocking.is_empty() {
        let mut creatures = vec![creature];
        for b in game.battlefield.iter().copied() {
            if b != creature
                && game.obj(b).attacking.is_some()
                && (game.obj(creature).blocking.contains(&b) || game.obj(b).blocked_by.contains(&creature))
            {
                creatures.push(b);
            }
        }
        for id in creatures {
            let zcc = game.obj(id).zcc;
            game.no_combat_damage.push((id, zcc, true));
        }
    }
    Some(())
}

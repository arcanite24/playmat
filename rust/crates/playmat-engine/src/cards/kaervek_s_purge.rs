//! Kaervek's Purge: "Destroy target creature with mana value X. If that creature dies this way, Kaervek's Purge deals
//! damage equal to the creature's power to the creature's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KaerveksPurge.KaerveksPurgeEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let ctrl = game.obj(creature).controller;
    let power = game.power_toughness(creature).0;
    let old_zcc = game.obj(creature).zcc;
    destroy(game, creature);
    if game.obj(creature).zone != Zone::Battlefield {
        state_based_actions(game);
        if game.obj(creature).zcc == old_zcc + 1 && game.obj(creature).zone != Zone::Graveyard {
            return Some(());
        }
        if power > 0 {
            deal_damage(game, cx.source_id(), Target::Player(ctrl), power, false);
        }
    }
    Some(())
}

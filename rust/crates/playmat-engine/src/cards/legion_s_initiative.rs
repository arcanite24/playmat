//! Legion's Initiative: "{R}{W}, Exile Legion's Initiative: Exile all creatures you control. At the beginning of the
//! next combat, return those cards to the battlefield under their owner's control and those creatures gain haste until
//! end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("LegionsInitiative.LegionsInitiativeExileEffect", exile_all),
    Handler::effect("LegionsInitiative.LegionsInitiativeReturnFromExileEffect", return_all),
];

/// Exiles all creatures the controller controls and records the exiled non-token cards under `cx.source` so the
/// companion `CreateNextCombatDelayedEffect` returns them at the beginning of the next combat.
fn exile_all(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    for creature in &creatures {
        if game.obj(*creature).zone == Zone::Battlefield {
            game.move_to(*creature, Zone::Exile);
        }
    }
    for creature in creatures {
        let o = game.obj(creature);
        if o.zone == Zone::Exile && !o.token {
            game.obj_mut(creature).exiled_with = Some((src, src_zcc));
            if !game.exiled_for_source.contains(&(src, src_zcc, creature)) {
                game.exiled_for_source.push((src, src_zcc, creature));
            }
        }
    }
    Some(())
}

/// Returns the non-token cards exiled by `exile_all` to the battlefield under their owners' control and grants them
/// haste until end of turn.
fn return_all(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, src_zcc) = cx.source;
    let cards: Vec<ObjId> =
        game.exiled_for_source.iter().filter_map(|&(s, z, c)| (s == src && z == src_zcc).then_some(c)).collect();
    game.exiled_for_source.retain(|&(s, z, _)| s != src || z != src_zcc);
    for card in cards {
        let o = game.obj(card);
        if o.zone == Zone::Exile && !o.token && o.exiled_with == Some((src, src_zcc)) {
            let owner = o.owner;
            enter_battlefield(game, d, card, owner, false);
            if d.stopped() {
                return None;
            }
            if game.obj(card).zone == Zone::Battlefield {
                grant(game, card, &AbilityDef::HasteAbility);
            }
        }
    }
    Some(())
}

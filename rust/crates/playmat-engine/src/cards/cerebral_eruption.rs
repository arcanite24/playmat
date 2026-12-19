//! Cerebral Eruption: "Target opponent reveals the top card of their library. Cerebral Eruption deals damage equal to
//! the revealed card's mana value to that player and each creature they control. If a land card is revealed this way,
//! return Cerebral Eruption to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CerebralEruption.CerebralEruptionEffect", apply)];

/// Reveals the top card of target opponent's library, deals damage equal to its mana value to that opponent and each
/// creature they control, and returns the spell to its owner's hand if a land card was revealed.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opponent) = cx.player(0) else {
        return Some(());
    };
    let Some(top) = game.player(opponent).library.first().copied() else {
        return Some(());
    };
    let src = cx.source_id();
    if crate::log::kept(game) {
        let line = format!(
            "{} reveals {} from the top of their library ({}).",
            crate::log::player(opponent),
            crate::log::object(game, top),
            crate::log::object(game, src)
        );
        crate::log::inform(game, line);
    }
    let damage = game.obj(top).def.mana_value() as i32;
    let is_land = game.obj(top).def.is(CardType::Land);
    deal_damage(game, src, Target::Player(opponent), damage, false);
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == opponent && !o.phased_out && game.has_type(id, CardType::Creature)
        })
        .collect();
    for perm in creatures {
        deal_damage(game, src, Target::Obj(perm), damage, false);
    }
    if is_land && game.obj(src).zone == Zone::Stack {
        game.move_to(src, Zone::Hand);
    }
    Some(())
}

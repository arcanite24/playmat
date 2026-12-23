//! Aurra Sing, Bane of Jedi: "+1: You may have Aurra Sing deal 2 damage to target creature. If you don't, she deals
//! 1 damage to you. -6: Each player discards their hand and sacrifices all creatures they control. Each player's
//! life total becomes 1."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AurraSingBaneOfJedi.AurraSingBaneOfJediEffect", plus_one),
    Handler::effect("AurraSingBaneOfJedi.SacrificeAllEffect", sacrifice_all),
];

fn plus_one(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    let msg = format!("Deal 2 damage to {}?", game.obj(target).def.name);
    if choose_use(game, d, you, &msg)? {
        deal_damage(game, cx.source_id(), Target::Obj(target), 2, false);
    } else {
        deal_damage(game, cx.source_id(), Target::Player(you), 1, false);
    }
    Some(())
}

/// XMage's SacrificeAllEffect sacrifices all creatures the ability's controller controls.
fn sacrifice_all(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let ids: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .collect();
    for id in ids {
        if game.obj(id).zone == Zone::Battlefield {
            sacrifice(game, id);
        }
    }
    Some(())
}

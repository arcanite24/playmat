//! Stuffy Doll: "As Stuffy Doll enters the battlefield, choose a player. Indestructible. Whenever Stuffy Doll is dealt
//! damage, it deals that much damage to the chosen player. {T}: Stuffy Doll deals 1 damage to itself."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StuffyDoll.StuffyDollEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(chosen) = game.obj(cx.source_id()).chosen_player else {
        return Some(());
    };
    let amount = cx.item.x;
    if amount > 0 && !game.player(chosen).lost {
        deal_damage(game, cx.source_id(), Target::Player(chosen), amount, false);
    }
    Some(())
}

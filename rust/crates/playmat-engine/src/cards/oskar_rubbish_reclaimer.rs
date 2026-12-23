//! Oskar, Rubbish Reclaimer: "This spell costs {1} less to cast for each different mana value among cards in your
//! graveyard. Whenever you discard a nonland card, you may cast it from your graveyard."

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[
    Handler::value("OskarRubbishReclaimer.OskarRubbishReclaimerValue", distinct_mv_in_gy),
    Handler::effect("OskarRubbishReclaimer.OskarRubbishReclaimerCastEffect", apply),
];

fn distinct_mv_in_gy(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mvs: HashSet<u32> = game.player(you).graveyard.iter().map(|&c| game.obj(c).def.mana_value()).collect();
    mvs.len() as i32
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.item.discarded else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let e = EffectDef::MayCastTargetCardEffect { any_mana: false, free: false, then_exile: false };
    cx.run_on(game, d, &[e], vec![Target::Obj(card)]);
    if d.stopped() {
        return None;
    }
    let _ = you;
    Some(())
}

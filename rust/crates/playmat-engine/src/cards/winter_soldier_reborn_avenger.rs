//! Winter Soldier, Reborn Avenger: "Whenever Winter Soldier attacks, return target creature card with mana value
//! less than or equal to Winter Soldier's power from your graveyard to the battlefield. If a Hero enters this way,
//! it enters with an additional +1/+1 counter on it."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WinterSoldierRebornAvenger.WinterSoldierRebornAvengerEffect", apply),
    Handler::predicate("WinterSoldierRebornAvenger.WinterSoldierRebornAvengerPredicate", can_target),
];

fn can_target(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    let power = game.power_toughness(src).0;
    (game.obj(id).def.mana_value() as i32) <= power
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let is_hero = game.obj(card).def.has_subtype("Hero");
    let you = cx.controller();
    if is_hero {
        let zcc = game.obj(card).zcc;
        game.enter_counters.push((card, zcc, 1));
    }
    if !put_cards(game, d, you, &[card], PutCards::Battlefield) {
        return None;
    }
    Some(())
}

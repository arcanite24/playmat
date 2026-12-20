//! Timeline Culler: "Haste. You may cast this card from your graveyard using its warp ability. Warp: {B}, Pay 2 life."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::as_though("TimelineCuller.TimelineCullerEffect", AsThough::PlayThen(play, mark_warped)).in_any_zone(),
];

/// `CAST_FROM_NOT_OWN_HAND_ZONE`: allows casting this card from your graveyard at sorcery speed using its warp
/// ability's mana cost and additional 2-life cost.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if id != cx.source || seat != cx.controller || game.obj(id).zone != Zone::Graveyard || !sorcery_speed(game, seat) {
        return None;
    }
    let life_cost = CostDef::PayLifeCost { amount: 2 };
    if !can_pay_cost(game, seat, id, &life_cost) {
        return None;
    }
    let warp_cost = game.obj(id).def.abilities.iter().find_map(|a| match a {
        AbilityDef::WarpAbility { cost, .. } => ManaCost::parse(cost).ok(),
        _ => None,
    })?;
    Some(PlayWay { mana: Some(warp_cost), costs: vec![life_cost] })
}

/// Marks the spell cast from the graveyard via this effect as warped so it triggers the end-step warp exile and sets
/// `void_this_turn`.
fn mark_warped(game: &mut Game, _d: &mut dyn Decider, _source: ObjId, _controller: Seat, spell: ObjId) -> Option<()> {
    game.obj_mut(spell).warped = true;
    game.void_this_turn = true;
    Some(())
}

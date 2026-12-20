//! Sabin, Master Monk: "Double strike. Blitz: {2}{R}{R}, Discard a card. You may cast this card from your graveyard
//! using its blitz ability."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::as_though("SabinMasterMonk.SabinMasterMonkEffect", AsThough::PlayThen(play, mark_blitzed)).in_any_zone(),
];

/// `CAST_FROM_NOT_OWN_HAND_ZONE`: allows casting this card from your graveyard using its blitz ability.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if id != cx.source || seat != cx.controller || game.obj(id).zone != Zone::Graveyard {
        return None;
    }
    let (mana, extra_costs) = game.obj(id).def.abilities.iter().find_map(|a| match a {
        AbilityDef::BlitzAbility { mana, cost, .. } => Some((ManaCost::parse(mana).ok()?, cost.clone())),
        _ => None,
    })?;
    if !extra_costs.iter().all(|c| can_pay_cost(game, seat, id, c)) {
        return None;
    }
    let (_, blitzed) = game.obj(id).def.blitz()?;
    if !castable(game, seat, id, &blitzed) {
        return None;
    }
    Some(PlayWay { mana: Some(mana), costs: extra_costs })
}

/// Marks the spell cast via this effect as blitzed so it gains haste, the death draw, and the end-step sacrifice.
fn mark_blitzed(game: &mut Game, _d: &mut dyn Decider, _source: ObjId, _controller: Seat, spell: ObjId) -> Option<()> {
    game.obj_mut(spell).blitzed = true;
    Some(())
}

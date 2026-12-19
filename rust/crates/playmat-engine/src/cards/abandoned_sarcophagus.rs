//! Abandoned Sarcophagus: "You may cast nonland cards with cycling from your graveyard. If a card with cycling would
//! be put into your graveyard from anywhere and it wasn't cycled, exile it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "AbandonedSarcophagus.AbandonedSarcophagusReplacementEffect",
    &[EventType::ZoneChange],
    applies,
    replace,
)];

/// True when a card you own that has a cycling ability would be put into your graveyard from anywhere without
/// currently being discarded to pay its own cycling ability's cost.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.to != Some(Zone::Graveyard) {
        return false;
    }
    let Some(id) = ev.target else { return false };
    let o = game.obj(id);
    if o.token || o.owner != cx.controller {
        return false;
    }
    if !has_cycling(game, id) {
        return false;
    }
    !(ev.from == Some(Zone::Hand) && being_cycled(game, id))
}

/// Checks whether the card has a cycling ability (printed, or granted while on the battlefield).
fn has_cycling(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    o.def.abilities.iter().any(|a| matches!(a, AbilityDef::CyclingAbility { .. }))
        || (o.zone == Zone::Battlefield
            && game.granted_abilities(id).iter().any(|a| matches!(a, AbilityDef::CyclingAbility { .. })))
}

/// While paying a cycling ability's `DiscardSourceCost`, that ability is already on top of the stack for this card.
fn being_cycled(game: &Game, id: ObjId) -> bool {
    let Some(top) = game.stack.last() else { return false };
    if top.card != id {
        return false;
    }
    let Some((idx, zcc)) = top.ability else { return false };
    let o = game.obj(id);
    if o.zcc != zcc {
        return false;
    }
    let def = top.def.as_deref().unwrap_or(&o.def);
    matches!(def.abilities.get(idx), Some(AbilityDef::CyclingAbility { .. }))
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    false
}

//! Void Maw: "Trample. If another creature would die, exile it instead. Put a card exiled with Void Maw into its
//! owner's graveyard: Void Maw gets +2/+2 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement("VoidMaw.VoidMawEffect", &[EventType::ZoneChange], applies, replace),
    Handler::pay_cost("VoidMaw.VoidMawCost", can_pay, pay),
];

/// Matches another creature going from the battlefield to a graveyard.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::ZoneChange || ev.from != Some(Zone::Battlefield) || ev.to != Some(Zone::Graveyard) {
        return false;
    }
    let Some(target) = ev.target else {
        return false;
    };
    target != cx.source && game.has_type(target, CardType::Creature)
}

/// Exiles the dying creature instead and links it to Void Maw's exile zone.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    if let Some(target) = ev.target {
        let zcc = game.obj(cx.source).zcc;
        if !game.exiled_for_source.iter().any(|&(s, z, c)| s == cx.source && z == zcc && c == target) {
            game.exiled_for_source.push((cx.source, zcc, target));
        }
    }
    false
}

/// Cards currently in exile that were exiled by this Void Maw.
fn linked_exiled(game: &Game, source: ObjId) -> Vec<ObjId> {
    let zcc = game.obj(source).zcc;
    game.exiled_for_source
        .iter()
        .filter(|&&(s, z, c)| {
            s == source && z == zcc && game.obj(c).zone == Zone::Exile && !game.obj(c).token
        })
        .map(|&(_, _, c)| c)
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !linked_exiled(game, cx.source).is_empty()
}

/// Moves a chosen card exiled with Void Maw into its owner's graveyard.
fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let exiled = linked_exiled(game, cx.source);
    if exiled.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards(game, d, cx.seat, &exiled, &exiled, 1, 1, "card exiled with this permanent")?;
    let Some(&card) = chosen.first() else {
        return Some(false);
    };
    if game.obj(card).zone != Zone::Exile {
        return Some(false);
    }
    let zcc = game.obj(cx.source).zcc;
    game.exiled_for_source.retain(|&(s, z, c)| !(s == cx.source && z == zcc && c == card));
    game.move_to(card, Zone::Graveyard);
    Some(game.obj(card).zone == Zone::Graveyard)
}

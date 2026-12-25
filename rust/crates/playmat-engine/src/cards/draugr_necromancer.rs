//! Draugr Necromancer: "If a nontoken creature an opponent controls would die, exile that card with an ice counter
//! on it instead. You may cast spells from among cards in exile your opponents own with ice counters on them, and
//! you may spend mana from snow sources as though it were mana of any color to cast those spells."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "DraugrNecromancer.DraugrNecromancerReplacementEffect",
        &[EventType::ZoneChange],
        dies_applies,
        dies_replace,
    ),
    Handler::as_though(
        "DraugrNecromancer.DraugrNecromancerCastFromExileEffect",
        AsThough::Play(cast_exiled),
    ),
    Handler::as_though(
        "DraugrNecromancer.DraugrNecromancerSpendAnyManaEffect",
        AsThough::SpendManaAsAnyColor(spend_any),
    ),
];

fn dies_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::ZoneChange || ev.from != Some(Zone::Battlefield) || ev.to != Some(Zone::Graveyard) {
        return false;
    }
    let Some(target) = ev.target else {
        return false;
    };
    let o = game.obj(target);
    !o.token && o.controller != cx.controller && game.has_type(target, CardType::Creature)
}

fn dies_replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(target) = ev.target else {
        return false;
    };
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone == Zone::Exile {
        add_counters_by(game, target, "ice", 1, Some(cx.controller));
    }
    ev.to = Some(Zone::Exile);
    true
}

fn cast_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile {
        return None;
    }
    let o = game.obj(id);
    if o.owner == cx.controller || face.types.contains(&CardType::Land) || o.counter("ice") <= 0 {
        return None;
    }
    Some(PlayWay::default())
}

fn spend_any(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId) -> bool {
    if seat != cx.controller {
        return false;
    }
    let o = game.obj(id);
    o.owner != cx.controller && o.counter("ice") > 0
}

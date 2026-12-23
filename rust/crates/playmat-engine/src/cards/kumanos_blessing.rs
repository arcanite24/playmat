//! Kumano's Blessing: "Flash. Enchant creature. If a creature dealt damage by enchanted creature this turn would
//! die, exile it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "KumanosBlessing.KumanosBlessingEffect",
    &[EventType::ZoneChange],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.from != Some(Zone::Battlefield) || ev.to != Some(Zone::Graveyard) {
        return false;
    }
    let Some(target) = ev.target else {
        return false;
    };
    if !game.has_type(target, CardType::Creature) {
        return false;
    }
    let Some(enchanted) = game.attached(cx.source) else {
        return false;
    };
    let zcc = game.obj(target).zcc;
    game.damaged_by_source
        .iter()
        .any(|&(src, dmg, dz)| src == enchanted && dmg == target && dz == zcc)
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    false
}

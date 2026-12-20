//! Comeuppance: "Prevent all damage that would be dealt to you and planeswalkers you control this turn by sources
//! you don't control. If damage from a creature source is prevented this way, Comeuppance deals that much damage
//! to that creature. If damage from a noncreature source is prevented this way, Comeuppance deals that much damage
//! to the source's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Comeuppance.ComeuppanceEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// `game.getControllerId` / owner fallback for a damage source object
fn source_controller(game: &Game, id: ObjId) -> Seat {
    if let Some(item) = game.stack.iter().find(|i| i.card == id && i.ability.is_none()) {
        return item.controller;
    }
    let o = game.obj(id);
    if o.zone == Zone::Battlefield || o.zone == Zone::Stack || game.lookback.contains(&id) {
        o.controller
    } else {
        o.owner
    }
}

/// Preventable damage to you or a planeswalker you control from a source you don't control
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) {
        return false;
    }
    let Some(src) = ev.source else { return false };
    let protected = match ev.kind {
        EventType::DamagePlayer => ev.player == cx.controller,
        EventType::DamagePermanent => ev.target.is_some_and(|t| {
            game.obj(t).zone == Zone::Battlefield
                && game.obj(t).controller == cx.controller
                && game.has_type(t, CardType::Planeswalker)
        }),
        _ => false,
    };
    protected && cx.opponent(source_controller(game, src))
}

/// Prevents all the damage, then deals that much damage to the creature source or noncreature source's controller
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 {
        if let Some(src) = ev.source {
            let is_permanent = game.obj(src).zone == Zone::Battlefield || game.lookback.contains(&src);
            if is_permanent && game.has_type(src, CardType::Creature) {
                if game.obj(src).zone == Zone::Battlefield {
                    deal_damage(game, cx.source, Target::Obj(src), prevented, false);
                }
            } else {
                let ctrl = source_controller(game, src);
                deal_damage(game, cx.source, Target::Player(ctrl), prevented, false);
            }
        }
    }
    true
}

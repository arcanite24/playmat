//! Turf War: "When Turf War enters, for each player, put a contested counter on target land that player controls.
//! Whenever a creature deals combat damage to a player, if that player controls one or more lands with contested
//! counters on them, that creature's controller gains control of one of those lands of their choice and untaps it."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TurfWar.TurfWarTriggeredAbility",
        "new DealsDamageToAPlayerAllTriggeredAbility(new TurfWarControlEffect(), StaticFilters.FILTER_PERMANENT_CREATURE, false, SetTargetPointer.PLAYER, true, false)",
        damaged_has_contested,
    ),
    Handler::effect("TurfWar.TurfWarControlEffect", apply),
    Handler::predicate("TurfWar.TurfWarPredicate", has_contested),
];

fn contested_lands(game: &Game, player: Seat) -> Vec<ObjId> {
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == player && game.has_type(id, CardType::Land) && o.counter("contested") > 0
        })
        .collect()
}

/// `DealsDamageToAPlayerAllTriggeredAbility` with `affectController=false` puts the damager's controller in
/// `item.targets`; recover the actual damaged player from `game.watch.damage`.
fn combat_damaged_player(game: &Game, damager: ObjId) -> Option<Seat> {
    game.watch.damage.iter().rev().find_map(|d| {
        if d.source == damager && d.combat {
            match d.to {
                Target::Player(p) => Some(p),
                Target::Obj(_) => None,
            }
        } else {
            None
        }
    })
}

fn damaged_has_contested(game: &Game, item: &StackItem) -> bool {
    let Some((damager, _)) = item.combat_damager else {
        return false;
    };
    let Some(damaged) = combat_damaged_player(game, damager) else {
        return false;
    };
    !contested_lands(game, damaged).is_empty()
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((damager, damager_zcc)) = cx.item.combat_damager else {
        return Some(());
    };
    let Some(damaged) = combat_damaged_player(game, damager) else {
        return Some(());
    };
    let damager_ctrl = {
        let o = game.obj(damager);
        if o.zone == Zone::Battlefield && o.zcc == damager_zcc {
            o.controller
        } else if let Some(seen) =
            game.watch.left_battlefield.iter().rev().find(|l| l.id == damager && l.zcc == damager_zcc)
        {
            seen.controller
        } else {
            o.controller
        }
    };
    let lands = contested_lands(game, damaged);
    if lands.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, damager_ctrl, &lands, &lands, 1, 1, "land with a contested counter")?;
    let Some(&land) = chosen.first() else {
        return Some(());
    };
    let zcc = game.obj(land).zcc;
    let before = game.obj(land).controller;
    game.control_changes.push(ControlChange {
        target: land,
        zcc,
        to: damager_ctrl,
        before,
        until: ControlUntil::Forever,
    });
    if before != damager_ctrl {
        set_controller(game, land, damager_ctrl);
    }
    refresh_control(game);
    game.obj_mut(land).tapped = false;
    Some(())
}

fn has_contested(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.obj(id).counter("contested") > 0
}

//! Jar Jar Binks: "Jar Jar Binks can't block. When Jar Jar Binks enters, target opponent gains control of it. At the
//! beginning of combat on your turn, tap the creature you control with the highest power. If two or more creatures are
//! tied for the greatest power, you choose one of them."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("JarJarBinks.JarJarBinksEffect", apply),
    Handler::effect("JarJarBinks.JarJarBinksTapEffect", tap_highest_power),
];

/// Gives target opponent permanent control of Jar Jar Binks while it remains the same permanent on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let before = game.obj(src).controller;
    let zcc = game.obj(src).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: src,
        zcc,
        to: opponent,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != opponent {
        set_controller(game, src, opponent);
    }
    refresh_control(game);
    Some(())
}

/// Taps the creature you control with the greatest power (choosing one if tied).
fn tap_highest_power(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<(ObjId, i32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .map(|id| (id, game.power_toughness(id).0))
        .collect();
    let Some(max_power) = creatures.iter().map(|&(_, p)| p).max() else {
        return Some(());
    };
    let tied: Vec<ObjId> = creatures.iter().filter(|&&(_, p)| p == max_power).map(|&(id, _)| id).collect();
    let target = if tied.len() == 1 {
        tied[0]
    } else {
        let chosen = pick_objects(game, d, you, &tied, 1, 1)?;
        let Some(&id) = chosen.first() else { return Some(()) };
        id
    };
    if game.obj(target).zone == Zone::Battlefield {
        tap(game, target);
    }
    Some(())
}

//! Clambassadors: "Whenever Clambassadors deals damage to a player, choose an artifact, creature, or land you
//! control. That player gains control of that permanent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Clambassadors.ClambassadorsEffect", apply)];

/// Chooses an artifact, creature, or land controlled by the ability's controller and gives control of it to the
/// damaged player indefinitely.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let eligible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.obj(p).controller == you
                && (game.has_type(p, CardType::Artifact)
                    || game.has_type(p, CardType::Creature)
                    || game.has_type(p, CardType::Land))
        })
        .collect();
    if eligible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &eligible, &eligible, 1, 1, &item_rule(game, cx.item))?;
    let Some(&perm) = chosen.first() else {
        return Some(());
    };
    let Some(opponent) = cx.player(0) else {
        return Some(());
    };
    let before = game.obj(perm).controller;
    let zcc = game.obj(perm).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: perm,
        zcc,
        to: opponent,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != opponent {
        set_controller(game, perm, opponent);
    }
    refresh_control(game);
    if log::kept(game) {
        let line = format!("{} has gained control of {}", log::player(opponent), log::object(game, perm));
        log::inform(game, line);
    }
    Some(())
}

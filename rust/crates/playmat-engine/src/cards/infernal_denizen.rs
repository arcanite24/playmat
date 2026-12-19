//! Infernal Denizen: "At the beginning of your upkeep, sacrifice two Swamps. If you can't, tap Infernal Denizen,
//! and an opponent may gain control of a creature you control of their choice for as long as Infernal Denizen
//! remains on the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InfernalDenizen.InfernalDenizenEffect", apply)];

/// Note: XMage Java constructs `new SacrificeTargetCost(filter)` with default count 1 (not 2).
/// This handler matches XMage Java's exact behavior.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    let rule = item_rule(game, cx.item);
    let swamps: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == ctrl && game.has_subtype(id, "Swamp"))
        .collect();
    if !swamps.is_empty() {
        let chosen = choose_cards(game, d, ctrl, &swamps, &swamps, 1, 1, &rule)?;
        if let Some(&swamp) = chosen.first() {
            sacrifice(game, swamp);
            return Some(());
        }
    }
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    tap(game, src);
    let opps: Vec<Seat> = (1..game.seats())
        .map(|k| (ctrl + k) % game.seats())
        .filter(|&p| !game.player(p).lost)
        .collect();
    if opps.is_empty() {
        return Some(());
    }
    let opp = if opps.len() == 1 && !game.player(ctrl).auto_target_off {
        opps[0]
    } else {
        loop {
            match ask(game, d, ctrl, &Query::Target { players: opps.clone(), objs: Vec::new(), required: true }) {
                Answer::Player(p) if opps.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == ctrl && game.has_type(id, CardType::Creature))
        .collect();
    let picked = choose_cards(game, d, opp, &creatures, &creatures, 0, 1, &rule)?;
    if let Some(&perm) = picked.first() {
        if game.obj(perm).zone == Zone::Battlefield {
            let before = game.obj(perm).controller;
            let zcc = game.obj(perm).zcc;
            game.control_changes.push(crate::state::ControlChange {
                target: perm,
                zcc,
                to: opp,
                before,
                until: crate::state::ControlUntil::SourceLeaves(src, src_zcc),
            });
            if before != opp {
                set_controller(game, perm, opp);
            }
            refresh_control(game);
        }
    }
    Some(())
}

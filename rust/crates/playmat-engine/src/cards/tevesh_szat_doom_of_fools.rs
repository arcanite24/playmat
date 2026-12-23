//! Tevesh Szat, Doom of Fools: "+1: You may sacrifice another creature or planeswalker. If you do, draw two cards,
//! then draw another card if the sacrificed permanent was a commander."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TeveshSzatDoomOfFools.TeveshSzatDoomOfFoolsSacrificeEffect", apply),
    Handler::effect("TeveshSzatDoomOfFools.TeveshSzatDoomOfFoolsCommanderEffect", gain_all_commanders),
];

/// Sacrifices another creature or planeswalker controlled by the player, then draws two cards (plus one more if the
/// sacrificed permanent was a commander).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            id != src
                && !o.phased_out
                && o.controller == you
                && (game.has_type(id, CardType::Creature) || game.has_type(id, CardType::Planeswalker))
        })
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &candidates, &candidates, 1, 1, &rule)?;
    let Some(&perm) = chosen.first() else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let perm_zcc = game.obj(perm).zcc;
    let is_commander = game.obj(perm).is_commander;
    sacrifice(game, perm);
    if game.obj(perm).zone == Zone::Battlefield && game.obj(perm).zcc == perm_zcc {
        return Some(());
    }
    draw(game, you, 2);
    if is_commander {
        draw(game, you, 1);
    }
    Some(())
}

fn gain_all_commanders(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let bf_commanders: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).is_commander)
        .collect();
    for id in bf_commanders {
        let before = game.obj(id).controller;
        let zcc = game.obj(id).zcc;
        game.control_changes.push(crate::state::ControlChange {
            target: id,
            zcc,
            to: you,
            before,
            until: crate::state::ControlUntil::Forever,
        });
        if before != you {
            set_controller(game, id, you);
        }
    }
    refresh_control(game);
    let cmd_commanders: Vec<ObjId> = game
        .command
        .iter()
        .copied()
        .filter(|&id| game.obj(id).is_commander)
        .collect();
    if !cmd_commanders.is_empty()
        && !put_cards(game, d, you, &cmd_commanders, crate::card::PutCards::Battlefield)
    {
        return None;
    }
    Some(())
}

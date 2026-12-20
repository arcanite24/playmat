//! Sadistic Shell Game: "Starting with the next opponent in turn order, each player chooses a creature you don't
//! control. Destroy the chosen creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SadisticShellGame.SadisticShellGameEffect", apply)];

/// Starting with the next opponent in turn order and ending with the controller, each player chooses a creature the
/// controller doesn't control, then destroys all chosen creatures.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller != you && game.has_type(o, CardType::Creature))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let seats = game.seats();
    let mut order = Vec::with_capacity(seats);
    for i in 1..seats {
        order.push((you + i) % seats);
    }
    order.push(you);
    let rule = item_rule(game, cx.item);
    let mut to_destroy = Vec::new();
    for p in order {
        if game.player(p).lost {
            continue;
        }
        let chosen = choose_cards(game, d, p, &possible, &possible, 1, 1, &rule)?;
        if let Some(perm) = chosen.first().copied() {
            if log::kept(game) {
                log::inform(game, format!("{} chooses to destroy {}", log::player(p), log::object(game, perm)));
            }
            if !to_destroy.contains(&perm) {
                to_destroy.push(perm);
            }
        }
    }
    for perm in to_destroy {
        if game.obj(perm).zone == Zone::Battlefield {
            destroy(game, perm);
        }
    }
    Some(())
}

//! Exotic Pets: "Create two 1/1 blue Fish creature tokens with 'This creature can't be blocked.' Then for each kind of
//! counter among creatures you control, put a counter of that kind on either of those tokens."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExoticPets.ExoticPetsEffect", apply).tokens(&["FishToken"])];

/// Creates two Fish tokens, gathers each distinct counter kind on creatures the controller controls, then puts one
/// counter of each kind onto one of the created tokens still on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let fish = cx.tokens.first()?;
    let before = game.objs.len();
    cx.create_tokens(game, d, fish, 2);
    if d.stopped() {
        return None;
    }
    let tokens: Vec<ObjId> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|&o| game.obj(o).token && game.obj(o).zone == Zone::Battlefield)
        .collect();
    if tokens.is_empty() {
        return Some(());
    }
    let mut kinds: Vec<String> = Vec::new();
    for &o in game.battlefield.iter() {
        if game.obj(o).controller == you && game.has_type(o, CardType::Creature) {
            for (name, count) in &game.obj(o).counters {
                if *count > 0 && !kinds.contains(name) {
                    kinds.push(name.clone());
                }
            }
        }
    }
    if kinds.is_empty() {
        return Some(());
    }
    if tokens.len() == 1 {
        let target = tokens[0];
        for kind in &kinds {
            add_counters_by(game, target, kind, 1, Some(you));
        }
        return Some(());
    }
    for kind in &kinds {
        let msg = format!("choose a token to add a {kind} counter to");
        let Some(&picked) = choose_cards(game, d, you, &tokens, &tokens, 1, 1, &msg)?.first() else {
            continue;
        };
        if game.obj(picked).zone == Zone::Battlefield {
            add_counters_by(game, picked, kind, 1, Some(you));
        }
    }
    Some(())
}

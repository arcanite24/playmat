//! Sanwell, Avenger Ace: "Whenever Sanwell becomes tapped, exile the top six cards of your library.
//! You may cast a Vehicle or artifact creature spell from among them. Then put the rest on the bottom
//! of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SanwellAvengerAce.SanwellAvengerAceEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(6).copied().collect();
    let mut exiled = Vec::with_capacity(top.len());
    for c in top {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            exiled.push(c);
        }
    }
    let castable: Vec<ObjId> = exiled
        .iter()
        .copied()
        .filter(|c| {
            game.has_type(*c, CardType::Artifact)
                && (game.has_subtype(*c, "Vehicle") || game.has_type(*c, CardType::Creature))
        })
        .collect();
    if !castable.is_empty() {
        let chosen = choose_cards(game, d, you, &castable, &castable, 0, 1, "")?;
        if let Some(&card) = chosen.first() {
            cast_allowed(game, d, you, card);
            if d.stopped() {
                return None;
            }
        }
    }
    let rest: Vec<ObjId> = exiled.into_iter().filter(|c| game.obj(*c).zone == Zone::Exile).collect();
    put_on_library(game, d, you, &rest, false, false);
    Some(())
}

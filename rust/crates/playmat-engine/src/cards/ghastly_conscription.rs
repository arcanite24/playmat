//! Ghastly Conscription: "Exile all creature cards from target player's graveyard in a face-down pile, shuffle that
//! pile, then manifest those cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GhastlyConscription.GhastlyConscriptionEffect", apply)];

/// Exiles every creature card from the target player's graveyard face down, shuffles the pile, then manifests them
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.player(0) else { return Some(()) };
    let cards: Vec<ObjId> = game
        .player(target)
        .graveyard
        .iter()
        .copied()
        .filter(|c| game.obj(*c).is(CardType::Creature))
        .collect();
    let mut exiled = Vec::new();
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_face_down = true;
            exiled.push(c);
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    game.rng.shuffle(&mut exiled);
    if log::kept(game) {
        log::inform(game, format!("{} shuffles the face-down pile", log::player(you)));
    }
    manifest(game, d, you, &exiled, false);
    Some(())
}

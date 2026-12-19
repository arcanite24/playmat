//! Cytoshape: "Choose a nonlegendary creature on the battlefield. Target creature becomes a copy of that creature
//! until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Cytoshape.CytoshapeEffect", apply)];

/// Chooses a nonlegendary creature on the battlefield (not targeted), then makes the target creature a copy of it
/// until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Creature) && !game.has_supertype(p, "Legendary"))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, "nonlegendary creature")?;
    let Some(&copy_from) = chosen.first() else { return Some(()) };
    let Some(copy_to) = cx.obj(0) else { return Some(()) };
    if game.obj(copy_from).zone == Zone::Battlefield && game.obj(copy_to).zone == Zone::Battlefield {
        let def = game.obj(copy_from).copiable();
        become_copy_until_end_of_turn(game, copy_to, def);
    }
    Some(())
}

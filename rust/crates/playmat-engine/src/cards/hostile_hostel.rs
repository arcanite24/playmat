//! Hostile Hostel // Creeping Inn: "Whenever Creeping Inn attacks, you may exile a creature card from your graveyard.
//! If you do, each opponent loses X life and you gain X life, where X is the number of creature cards exiled with
//! Creeping Inn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HostileHostel.CreepingInnEffect", apply)];

/// Optionally exiles a creature card from the controller's graveyard linked to this source, then drains each opponent
/// for the number of cards currently exiled with this source.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let creatures: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|c| game.obj(*c).is(CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &creatures, &creatures, 0, 1, "creature card in your graveyard")?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.exiled_for_source.push((src, zcc, card));
    }
    let mut exiled = Vec::new();
    for (s, z, c) in &game.exiled_for_source {
        if *s == src && *z == zcc && game.obj(*c).zone == Zone::Exile && !exiled.contains(c) {
            exiled.push(*c);
        }
    }
    let life_amount = exiled.len() as i32;
    for p in 0..game.seats() {
        if p != you {
            lose_life_by(game, p, life_amount, Some(src), false);
        }
    }
    gain_life(game, you, life_amount);
    Some(())
}

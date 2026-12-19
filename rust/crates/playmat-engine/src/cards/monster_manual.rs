//! Monster Manual // Zoological Study: "Mill five cards, then return a creature card milled this way to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MonsterManual.ZoologicalStudyEffect", apply)];

/// Mills five cards, then returns a creature card milled this way (auto-picked if only one) to your hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    if !top.is_empty() {
        note(game, EventKind::Milled, Some(you), None, None, top.len() as i32);
    }
    for &c in &top {
        game.move_to(c, Zone::Graveyard);
    }
    let creatures: Vec<ObjId> =
        top.into_iter().filter(|&c| game.obj(c).zone == Zone::Graveyard && game.has_type(c, CardType::Creature)).collect();
    let chosen = match creatures.len() {
        0 => return Some(()),
        1 => creatures[0],
        _ => {
            let picked = choose_cards(game, d, you, &creatures, &creatures, 1, 1, "creature card")?;
            let Some(&c) = picked.first() else { return Some(()) };
            c
        }
    };
    game.move_to(chosen, Zone::Hand);
    Some(())
}

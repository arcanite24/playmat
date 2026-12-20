//! Stonehewer Giant: "{1}{W}, {T}: Search your library for an Equipment card, put it onto the battlefield, attach it
//! to a creature you control, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StonehewerGiant.StonehewerGiantEffect", apply)];

/// Searches your library for an Equipment card, puts it onto the battlefield, attaches it to a creature you control,
/// then shuffles your library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let filter = Filter::of(vec![Pred::Subtype { s: "Equipment".into() }]);
    let found = search_library(game, d, you, &filter, 1, 1, src)?;
    if let Some(&card) = found.first() {
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
        if game.obj(card).zone == Zone::Battlefield && game.has_subtype(card, "Equipment") {
            let creatures: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&o| game.obj(o).controller == you && game.has_type(o, CardType::Creature))
                .collect();
            if !creatures.is_empty() {
                let chosen = choose_cards(game, d, you, &creatures, &creatures, 1, 1, "")?;
                if let Some(&target) = chosen.first() {
                    if game.obj(card).zone == Zone::Battlefield && game.obj(target).zone == Zone::Battlefield {
                        let target_zcc = game.obj(target).zcc;
                        game.attach_to(card, target, target_zcc);
                    }
                }
            }
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}

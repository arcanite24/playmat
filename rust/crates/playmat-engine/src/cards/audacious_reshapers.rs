//! Audacious Reshapers: "{T}, Sacrifice an artifact: Reveal cards from the top of your library until you reveal an
//! artifact card. Put that card onto the battlefield and the rest on the bottom of your library in a random order.
//! Audacious Reshapers deals damage to you equal to the number of cards revealed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AudaciousReshapers.AudaciousReshapersEffect", apply)];

/// Reveal from the top of your library until hitting an artifact card, put it onto the battlefield, put the remaining
/// revealed cards still in the library on the bottom in a random order, then deal damage equal to revealed count.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let library = game.player(you).library.clone();
    let mut revealed = Vec::new();
    let mut artifact = None;
    for card in library {
        revealed.push(card);
        if game.has_type(card, CardType::Artifact) {
            artifact = Some(card);
            break;
        }
    }
    let size = revealed.len() as i32;
    if let Some(card) = artifact {
        put_onto_battlefield(game, d, card, you);
    }
    let rest: Vec<ObjId> = revealed.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    put_on_library(game, d, you, &rest, false, false);
    if size > 0 {
        deal_damage(game, cx.source_id(), Target::Player(you), size, false);
    }
    Some(())
}

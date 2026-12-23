//! Tom Bombadil: "Whenever the final chapter ability of a Saga you control resolves, reveal cards from the top of
//! your library until you reveal a Saga card. Put that card onto the battlefield and the rest on the bottom of your
//! library in a random order. This ability triggers only once each turn."

use super::*;
use crate::state::Revealed;

pub const HANDLERS: &[Handler] = &[Handler::effect("TomBombadil.TomBombadilEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lib = game.player(you).library.clone();
    let mut revealed = Vec::new();
    let mut found = None;
    for id in lib {
        revealed.push(id);
        if game.obj(id).def.subtypes.iter().any(|s| s.eq_ignore_ascii_case("Saga")) {
            found = Some(id);
            break;
        }
    }
    if !revealed.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = revealed.iter().map(|&id| (id, Zone::Library)).collect();
        game.revealed.push(Revealed { source: cx.source_id(), zcc, paren: false, cards });
    }
    if let Some(id) = found {
        if !put_cards(game, d, you, &[id], crate::card::PutCards::Battlefield) {
            return None;
        }
        revealed.retain(|&r| r != id);
    }
    revealed.retain(|&r| game.obj(r).zone == Zone::Library);
    if !revealed.is_empty() && !put_cards(game, d, you, &revealed, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}

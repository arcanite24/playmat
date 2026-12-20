//! Niv-Mizzet, Supreme: "Flying. Hexproof from monocolored. Each instant and sorcery card in your graveyard that's
//! exactly two colors has jump-start."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::as_though("NivMizzetSupreme.NivMizzetSupremeEffect", AsThough::PlayThen(play, mark_flashback))];

/// Allows casting instant and sorcery cards in your graveyard that are exactly two colors for their mana cost plus
/// discarding a card (`JumpStartAbility`).
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    let o = game.obj(id);
    if seat != cx.controller || o.owner != seat || o.zone != Zone::Graveyard {
        return None;
    }
    if !face.is(CardType::Instant) && !face.is(CardType::Sorcery) {
        return None;
    }
    if game.player(seat).hand.is_empty() {
        return None;
    }
    let colors = game.colors(id);
    let color_count = crate::card::Color::ALL.iter().filter(|c| colors.contains(c)).count();
    if color_count != 2 {
        return None;
    }
    Some(PlayWay {
        mana: Some(face.cost.clone()),
        costs: vec![CostDef::DiscardCardCost {
            filter: crate::card::Filter(Vec::new()),
            amount: 1,
            different_names: false,
            random: false,
        }],
    })
}

/// Exiles the spell when it leaves the stack, matching jump-start's exile replacement (`flashback = true`).
fn mark_flashback(
    game: &mut Game,
    _d: &mut dyn Decider,
    _source: ObjId,
    _controller: Seat,
    spell: ObjId,
) -> Option<()> {
    game.obj_mut(spell).flashback = true;
    Some(())
}

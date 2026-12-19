//! Hei Bai, Forest Guardian: "When Hei Bai enters, reveal cards from the top of your library until you reveal a
//! Shrine card. You may put that card onto the battlefield. Then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeiBaiForestGuardian.HeiBaiForestGuardianEffect", apply)];

/// Reveals from the top of your library until a Shrine card is revealed, optionally puts it onto the battlefield,
/// then shuffles your library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut revealed = Vec::new();
    let mut found = None;
    for c in game.player(you).library.clone() {
        revealed.push(c);
        if game.has_subtype(c, "Shrine") {
            found = Some(c);
            break;
        }
    }
    if !revealed.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let shown = revealed.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    }
    if let Some(card) = found {
        let msg = format!("Put {} onto the battlefield?", game.obj(card).name());
        if choose_use(game, d, you, &msg)? && !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
            return None;
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}

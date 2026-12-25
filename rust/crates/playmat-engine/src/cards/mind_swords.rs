//! Mind Swords: "Each player exiles two cards from their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MindSwords.MindSwordsEffect", apply)];

/// In APNAP order starting with the active player, each player chooses up to two cards from their hand, then all
/// chosen cards are exiled simultaneously.
fn apply(game: &mut Game, d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let n = game.seats();
    let start = game.active.unwrap_or(0);
    let mut to_exile: Vec<ObjId> = Vec::new();
    for offset in 0..n {
        let p = (start + offset) % n;
        let hand: Vec<ObjId> = game.player(p).hand.clone();
        if hand.is_empty() {
            continue;
        }
        let k = hand.len().min(2);
        if hand.len() <= k {
            to_exile.extend(hand);
        } else {
            let chosen = choose_cards(game, d, p, &hand, &hand, k, k, "card to exile")?;
            to_exile.extend(chosen);
        }
    }
    for card in to_exile {
        if game.obj(card).zone == Zone::Hand {
            game.move_to(card, Zone::Exile);
        }
    }
    Some(())
}

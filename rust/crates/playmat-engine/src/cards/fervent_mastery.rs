//! Fervent Mastery: "You may pay {2}{R}{R} rather than pay this spell's mana cost. If the {2}{R}{R} cost was paid, an
//! opponent discards any number of cards, then draws that many cards."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("FerventMastery.FerventMasteryAlternativeCostEffect", apply)];

/// When cast for its alternative cost: an opponent you choose (`chooseTarget` of a not-targeted `TargetOpponent`)
/// discards any number of cards, then draws that many cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !game.obj(cx.source_id()).alternative_paid {
        return Some(());
    }
    let opponents: Vec<Seat> = (0..game.seats()).filter(|p| *p != you && !game.player(*p).lost).collect();
    if opponents.is_empty() {
        return Some(());
    }
    let opponent = loop {
        match ask(game, d, you, &Query::Target { players: opponents.clone(), objs: Vec::new(), required: true }) {
            Answer::Player(p) if opponents.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let hand = game.player(opponent).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, opponent, &hand, &hand, 0, hand.len(), "discard")?;
    for c in &chosen {
        discard_card(game, opponent, *c);
    }
    if !chosen.is_empty() {
        game.discarded_cards();
        draw(game, opponent, chosen.len());
    }
    Some(())
}

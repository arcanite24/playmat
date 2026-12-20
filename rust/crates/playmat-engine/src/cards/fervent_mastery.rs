//! Fervent Mastery: "You may pay {2}{R}{R} rather than pay this spell's mana cost. If the {2}{R}{R} cost was paid, an
//! opponent discards any number of cards, then draws that many cards. Search your library for up to three cards, put
//! them into your hand, shuffle, then discard three cards at random."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FerventMastery.FerventMasteryAlternativeCostEffect", apply),
    Handler::effect("FerventMastery.FerventMasteryEffect", search_and_discard),
];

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
    let chosen = choose_cards_rounds(game, d, opponent, &hand, 0, hand.len())?;
    for c in &chosen {
        discard_card(game, opponent, *c);
    }
    if !chosen.is_empty() {
        game.discarded_cards();
        draw(game, opponent, chosen.len());
    }
    Some(())
}

/// Search your library for up to three cards, put them into your hand, shuffle, then discard three cards at random.
fn search_and_discard(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let found = search_library(game, d, you, &crate::card::Filter::default(), 0, 3, cx.source_id())?;
    for c in found {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Hand);
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    discard_at_random(game, you, 3);
    Some(())
}

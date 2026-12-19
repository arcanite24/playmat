//! Bite of the Black Rose: "Will of the council - Starting with you, each player votes for sickness or psychosis. If
//! sickness gets more votes, creatures your opponents control get -2/-2 until end of turn. If psychosis gets more
//! votes or the vote is tied, each opponent discards two cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BiteOfTheBlackRose.BiteOfTheBlackRoseEffect", apply)];

/// Runs the two-choice vote starting with the controller (true = sickness, false = psychosis). If sickness wins,
/// opponents' creatures get -2/-2 until end of turn; otherwise each opponent discards two cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut sickness = 0i32;
    let mut psychosis = 0i32;
    for i in 0..game.seats() {
        let seat = (you + i) % game.seats();
        if game.player(seat).lost {
            continue;
        }
        let vote = choose_use(game, d, seat, "Sickness (-2/-2) or Psychosis (discard cards)?")?;
        if vote {
            sickness += 1;
            if log::kept(game) {
                log::inform(game, format!("{} voted for Sickness (-2/-2)", log::player(seat)));
            }
        } else {
            psychosis += 1;
            if log::kept(game) {
                log::inform(game, format!("{} voted for Psychosis (discard cards)", log::player(seat)));
            }
        }
    }
    if sickness > psychosis {
        for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
            if !game.obj(p).phased_out
                && game.obj(p).controller != you
                && game.has_type(p, CardType::Creature)
            {
                boost(game, p, -2, -2, Duration::EndOfTurn);
            }
        }
    } else {
        let eff = EffectDef::DiscardEachPlayerEffect {
            amount: Amount::Fixed(2),
            who: "opponent".into(),
        };
        cx.run(game, d, &[eff]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

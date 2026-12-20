//! Magik, Illyana Rasputin // Darkchild, Demon Uncaged:
//! Front: "At the beginning of your upkeep, exile the top card of your library. You may play that card this turn. At
//! the beginning of your end step, if you've sacrificed two or more permanents this turn, you may transform Magik."
//! Back: "At the beginning of your upkeep, exile cards from the top of your library until you exile a nonland card.
//! You may play those cards this turn. Pay 4 life: Darkchild gains indestructible until end of turn. Tap her."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("MagikIllyanaRasputin.MagikIllyanaRasputinCondition", sacrificed_two_or_more),
    Handler::effect("MagikIllyanaRasputin.MagikIllyanaRasputinEffect", exile_until_nonland),
];

/// `PermanentsSacrificedWatcher.getThisTurnSacrificedPermanents(you).size() >= 2`
fn sacrificed_two_or_more(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.sacrificed.iter().filter(|(s, _)| *s == you).count() >= 2
}

/// Exiles cards from the top of your library until a nonland card is exiled, then allows playing those exiled cards
/// until end of turn (`Duration.EndOfTurn`, `castOnly = false`, `anyMana = false`).
fn exile_until_nonland(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards = Vec::new();
    for c in game.player(you).library.clone() {
        cards.push(c);
        if !game.obj(c).def.is(CardType::Land) {
            break;
        }
    }
    let zone = if cx.item.ability.is_some() && game.obj(cx.source.0).zone != Zone::Battlefield {
        (cx.source.0, cx.source.1.saturating_sub(1))
    } else {
        cx.source
    };
    for &c in &cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some(zone);
        }
    }
    let turn = game.turn;
    for c in cards {
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.may_play = Some((you, turn));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.may_play_if = None;
            o.cast_only = false;
            o.any_mana = false;
        }
    }
    Some(())
}

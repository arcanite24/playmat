//! Sanar, Innovative First-Year: "Vivid: At the beginning of your first main phase, reveal cards from the top of your
//! library until you reveal X nonland cards, where X is the number of colors among permanents you control. For each of
//! those colors, you may exile a card of that color from among the revealed cards. Then shuffle. You may cast the
//! exiled cards this turn."

use super::*;
use crate::card::Filter;

pub const HANDLERS: &[Handler] = &[Handler::effect("SanarInnovativeFirstYear.SanarInnovativeFirstYearEffect", apply)];

/// Reveals from the top of your library until X nonland cards are revealed (X = colors among permanents you control).
/// Exiles up to X non-colorless revealed cards via `HumanPlayer.choose(Outcome, Cards, TargetCard)` (which uses
/// `TargetCard.possibleTargets` without calling `SanarInnovativeFirstYearTarget.canTarget`), shuffles, and allows
/// casting the exiled cards this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let colors = colors_among(game, you, cx.source_id(), &Filter::default());
    let count = colors.len();
    if count < 1 {
        return Some(());
    }
    let mut cards: Vec<ObjId> = Vec::new();
    for c in game.player(you).library.clone() {
        cards.push(c);
        if cards.iter().filter(|x| !game.obj(**x).is(CardType::Land)).count() >= count {
            break;
        }
    }
    let zcc = game.obj(cx.source_id()).zcc;
    let shown = cards.iter().map(|c| (*c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });

    let mut chosen: Vec<ObjId> = Vec::new();
    loop {
        let left: Vec<ObjId> =
            cards.iter().copied().filter(|c| !chosen.contains(c) && !game.colors(*c).is_empty()).collect();
        let prev_progress = game.target_progress.take();
        game.target_progress = Some(crate::state::TargetProgress {
            chosen_players: Vec::new(),
            chosen_objs: chosen.clone(),
            can_done: true,
        });
        let answer = ask(game, d, you, &Query::Cards { objs: left.clone(), required: false });
        game.target_progress = prev_progress;
        match answer {
            Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
            Answer::Obj(o) if left.contains(&o) => {
                chosen.push(o);
                if chosen.len() >= count || cards.iter().all(|c| chosen.contains(c) || game.colors(*c).is_empty()) {
                    break;
                }
            }
            Answer::Stop => return None,
            Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
            _ => break,
        }
        if d.stopped() {
            return None;
        }
    }

    let mut exiled: Vec<ObjId> = Vec::new();
    for c in chosen {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            exiled.push(c);
        }
    }

    shuffle_library(game, you);

    let turn = game.turn;
    for c in exiled {
        let o = game.obj_mut(c);
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.cast_only = true;
    }
    Some(())
}

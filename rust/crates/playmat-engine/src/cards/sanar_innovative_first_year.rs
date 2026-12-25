//! Sanar, Innovative First-Year: "Vivid: At the beginning of your first main phase, reveal cards from the top of your
//! library until you reveal X nonland cards, where X is the number of colors among permanents you control. For each of
//! those colors, you may exile a card of that color from among the revealed cards. Then shuffle. You may cast the
//! exiled cards this turn."

use super::*;
use crate::card::{Color, Filter};

pub const HANDLERS: &[Handler] = &[Handler::effect("SanarInnovativeFirstYear.SanarInnovativeFirstYearEffect", apply)];

/// Bipartite matching for Java's `ColorAssignment`: whether each card in `cards` can be assigned a distinct color from
/// `roles`.
fn can_assign(card_colors: &[Vec<Color>], roles: &[Color], idx: usize, used: u8) -> bool {
    if idx == card_colors.len() {
        return true;
    }
    for (r, role) in roles.iter().enumerate() {
        let bit = 1u8 << r;
        if (used & bit) != 0 {
            continue;
        }
        if card_colors[idx].contains(role) && can_assign(card_colors, roles, idx + 1, used | bit) {
            return true;
        }
    }
    false
}

/// Reveals from the top of your library until X nonland cards are revealed (X = colors among permanents you control).
/// You may exile up to one card for each of those colors from among the revealed cards, then shuffle, and each exiled
/// card may be cast this turn (`useCastSpellOnly = true`, `Duration.EndOfTurn`, `anyColor = false`).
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

    // Matches `SanarInnovativeFirstYearTarget` (`TargetCardInLibrary(0, count)` + `HumanPlayer.choose`):
    // - When `chosen` is empty, any non-colorless revealed card is legal (`canTarget` returns true before role check).
    // - Once 1+ cards are chosen, `ColorAssignment.getRoleCount(chosen + c) >= chosen.len() + 1` must hold.
    // - Supports toggling already-chosen cards and the `TargetImpl.choose` outer confirmation round.
    let mut chosen: Vec<ObjId> = Vec::new();
    let mut asked = false;
    'choose: loop {
        let before = chosen.len();
        loop {
            let left: Vec<ObjId> = cards
                .iter()
                .copied()
                .filter(|c| {
                    if chosen.contains(c) {
                        return false;
                    }
                    let cols = game.colors(*c);
                    if cols.is_empty() {
                        return false;
                    }
                    if chosen.is_empty() {
                        return true;
                    }
                    let mut cand_colors: Vec<Vec<Color>> = chosen.iter().map(|&id| game.colors(id)).collect();
                    cand_colors.push(cols);
                    can_assign(&cand_colors, &colors, 0, 0)
                })
                .collect();
            if asked && (chosen.len() >= count || left.is_empty()) {
                break 'choose;
            }
            asked = true;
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
                Answer::Obj(o) if left.contains(&o) => chosen.push(o),
                Answer::Stop => return None,
                Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
                _ => break,
            }
            if d.stopped() {
                return None;
            }
        }
        if chosen.len() == before {
            break;
        }
    }

    let mut exiled: Vec<ObjId> = Vec::new();
    for c in chosen {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            exiled.push(c);
        }
    }

    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;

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

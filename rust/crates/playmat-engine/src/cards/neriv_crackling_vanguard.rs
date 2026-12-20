//! Neriv, Crackling Vanguard: "Flying, deathtouch. When Neriv enters, create two 1/1 red Goblin creature tokens.
//! Whenever Neriv attacks, exile a number of cards from the top of your library equal to the number of differently
//! named tokens you control. During any turn you attacked with a commander, you may play those cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "NerivCracklingVanguard.NerivCracklingVanguardEffect",
    apply,
)];

/// Exiles top cards of the controller's library equal to the number of differently named tokens they control,
/// allowing them to be played during any turn they attacked with a commander.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut names: Vec<&str> = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == you && game.obj(o).token)
        .map(|&o| game.obj(o).name())
        .filter(|n| !n.is_empty())
        .collect();
    names.sort_unstable();
    names.dedup();
    let count = names.len();
    if count == 0 {
        return Some(());
    }
    let cards: Vec<ObjId> = game.player(you).library.iter().take(count).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let (src, zcc) = cx.source;
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.exiled_with = Some((src, zcc));
            o.may_play = Some((you, u32::MAX));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.may_play_if = Some(commander_attacked_this_turn);
            game.exiled_for_source.push((src, zcc, c));
        }
    }
    Some(())
}

/// True during `seat`'s turn if any commander attacked this turn (matching Java's
/// `CommanderAttackedThisTurnCondition`).
fn commander_attacked_this_turn(game: &Game, seat: Seat) -> bool {
    if game.active != Some(seat) {
        return false;
    }
    for s in 0..game.seats() {
        for &cmd in &game.player(s).commanders {
            if game.attacked_this_turn.iter().any(|&(id, _)| id == cmd) {
                return true;
            }
        }
    }
    false
}

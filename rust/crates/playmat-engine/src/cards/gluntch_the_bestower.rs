//! Gluntch, the Bestower: "Flying. At the beginning of your end step, choose a player. They put two +1/+1 counters on a
//! creature they control. Choose a second player to draw a card. Then choose a third player to create two Treasure
//! tokens."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GluntchTheBestower.GluntchTheBestowerEffect", apply).tokens(&["TreasureToken"])];

/// Living players in turn order starting from `you`.
fn living_players(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect()
}

/// Prompts `chooser` to pick one seat from `candidates`.
fn choose_player(game: &mut Game, d: &mut dyn Decider, chooser: Seat, candidates: &[Seat]) -> Option<Option<Seat>> {
    if candidates.is_empty() {
        return Some(None);
    }
    if candidates.len() == 1 && candidates[0] == chooser && !game.player(chooser).auto_target_off {
        return Some(Some(candidates[0]));
    }
    let q = Query::Target { players: candidates.to_vec(), objs: Vec::new(), required: true };
    loop {
        match ask(game, d, chooser, &q) {
            Answer::Player(p) if candidates.contains(&p) => return Some(Some(p)),
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
}

/// Chooses up to three distinct players: first puts two +1/+1 counters on a creature they control, second draws a
/// card, and third creates two Treasure tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);

    let all = living_players(game, you);
    let Some(first) = choose_player(game, d, you, &all)? else { return Some(()) };
    if log::kept(game) {
        log::inform(game, format!("{} has been chosen for the first effect.", log::player(first)));
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.obj(p).controller == first && game.has_type(p, CardType::Creature))
        .collect();
    if !creatures.is_empty() {
        let picked = choose_cards(game, d, first, &creatures, &creatures, 1, 1, &rule)?;
        if let Some(&c) = picked.first() {
            if game.obj(c).zone == Zone::Battlefield {
                add_counters_by(game, c, "+1/+1", 2, Some(first));
            }
        }
    }

    let remaining_second: Vec<Seat> = living_players(game, you).into_iter().filter(|&p| p != first).collect();
    let Some(second) = choose_player(game, d, you, &remaining_second)? else { return Some(()) };
    if log::kept(game) {
        log::inform(game, format!("{} has been chosen for the second effect.", log::player(second)));
    }
    draw(game, second, 1);

    let remaining_third: Vec<Seat> =
        living_players(game, you).into_iter().filter(|&p| p != first && p != second).collect();
    let Some(third) = choose_player(game, d, you, &remaining_third)? else { return Some(()) };
    if log::kept(game) {
        log::inform(game, format!("{} has been chosen for the third effect.", log::player(third)));
    }
    cx.run_as(game, d, &[token_effect(&cx.tokens[0], 2)], third);
    if d.stopped() {
        return None;
    }
    Some(())
}

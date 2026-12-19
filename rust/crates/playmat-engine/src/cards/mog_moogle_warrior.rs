//! Mog, Moogle Warrior: "Lifelink. Dance -- At the beginning of your end step, each player may discard a card. Each
//! player who discarded a card this way draws a card. If a creature card was discarded this way, you create a 1/2 white
//! Moogle creature token with lifelink. Then if a noncreature card was discarded this way, put a +1/+1 counter on each
//! Moogle you control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MogMoogleWarrior.MogMoogleWarriorEffect", apply).tokens(&["MoogleToken"])];

/// Each player may discard a card; each who does draws a card. If a creature card was discarded, create a Moogle
/// token; then if a noncreature card was discarded, put a +1/+1 counter on each Moogle you control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let rule = item_rule(game, cx.item);
    let mut choices: Vec<(Seat, ObjId)> = Vec::new();
    for k in 0..n {
        let p = (you + k) % n;
        if game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        if hand.is_empty() {
            continue;
        }
        let picked = choose_cards(game, d, p, &hand, &hand, 0, 1, &rule)?;
        if let Some(&c) = picked.first() {
            choices.push((p, c));
        }
    }
    let mut discarded_players: Vec<Seat> = Vec::new();
    let mut discarded_cards: Vec<ObjId> = Vec::new();
    for (p, c) in choices {
        discard_card(game, p, c);
        if !discarded_players.contains(&p) {
            discarded_players.push(p);
        }
        discarded_cards.push(c);
    }
    if !discarded_cards.is_empty() {
        game.discarded_cards();
    }
    for p in discarded_players {
        draw(game, p, 1);
    }
    let saw_creature = discarded_cards.iter().any(|&c| game.has_type(c, CardType::Creature));
    let saw_noncreature = discarded_cards.iter().any(|&c| !game.has_type(c, CardType::Creature));
    if saw_creature {
        cx.create_tokens(game, d, &cx.tokens[0], 1);
        if d.stopped() {
            return None;
        }
    }
    if !saw_noncreature {
        return Some(());
    }
    let moogles: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == you && game.has_subtype(o, "Moogle"))
        .collect();
    for m in moogles {
        add_counters_by(game, m, "+1/+1", 1, Some(you));
    }
    Some(())
}

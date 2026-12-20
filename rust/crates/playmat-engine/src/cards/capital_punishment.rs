//! Capital Punishment: "Council's dilemma: Starting with you, each player votes for death or taxes. Each opponent
//! sacrifices a creature for each death vote and discards a card for each taxes vote."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CapitalPunishment.CapitalPunishmentEffect", apply)];

/// Starting with the controller, each player votes death or taxes, then each opponent sacrifices a creature per death
/// vote and discards a card per taxes vote.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let players: Vec<Seat> = (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect();
    let mut death_count = 0;
    let mut taxes_count = 0;
    for (idx, &p) in players.iter().enumerate() {
        let msg = format!("Vote, step {} of {}", idx + 1, players.len());
        if choose_use(game, d, p, &msg)? {
            death_count += 1;
        } else {
            taxes_count += 1;
        }
    }
    if death_count > 0 {
        let rule = item_rule(game, cx.item);
        for &p in &players {
            if p == you {
                continue;
            }
            let creatures: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&o| game.obj(o).controller == p && game.has_type(o, CardType::Creature))
                .collect();
            if creatures.is_empty() {
                continue;
            }
            let count = (death_count as usize).min(creatures.len());
            let chosen = choose_cards(game, d, p, &creatures, &creatures, count, count, &rule)?;
            for c in chosen {
                if game.obj(c).zone == Zone::Battlefield {
                    sacrifice(game, c);
                }
            }
        }
    }
    if taxes_count > 0 {
        for &p in &players {
            if p == you {
                continue;
            }
            discard(game, d, p, taxes_count);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}

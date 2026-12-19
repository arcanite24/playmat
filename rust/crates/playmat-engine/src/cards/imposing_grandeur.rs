//! Imposing Grandeur: "Each player may discard their hand and draw cards equal to the greatest mana value of a
//! commander they own on the battlefield or in the command zone."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ImposingGrandeur.ImposingGrandeurEffect", apply)];

/// Players still in the game, from `you` in turn order (`getPlayersInRange`).
fn in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|p| !game.player(*p).lost).collect()
}

/// Computes each player's greatest commander mana value on the battlefield or in the command zone, then lets each
/// player discard their hand and draw that many cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let players = in_range(game, cx.controller());
    let mut amounts: Vec<(Seat, u32)> = Vec::with_capacity(players.len());
    for &p in &players {
        let max_mv = game
            .battlefield
            .iter()
            .chain(game.command.iter())
            .copied()
            .filter(|&id| {
                let o = game.obj(id);
                o.owner == p && o.is_commander
            })
            .map(|id| game.obj(id).def.mana_value())
            .max()
            .unwrap_or(0);
        amounts.push((p, max_mv));
    }
    for (p, amount) in amounts {
        let msg = format!("Discard your hand and draw {amount} cards?");
        if choose_use(game, d, p, &msg)? {
            let hand = game.player(p).hand.clone();
            for c in hand {
                discard_card(game, p, c);
            }
            game.discarded_cards();
            draw(game, p, amount as usize);
        }
    }
    Some(())
}

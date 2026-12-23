//! Runeflare Trap: "If an opponent drew three or more cards this turn, you may pay {R} rather than pay this
//! spell's mana cost. Runeflare Trap deals damage to target player equal to the number of cards in that player's
//! hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("RuneflareTrap.RuneflareTrapCondition", opponent_drew_three),
    Handler::value("RuneflareTrap.TargetPlayerCardsInHandCount", target_hand_size),
];

fn opponent_drew_three(game: &Game, you: Seat, _source: ObjId) -> bool {
    (0..game.seats()).any(|s| s != you && game.player(s).drawn >= 3)
}

fn target_hand_size(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(item) = game.resolving_item.as_ref() else { return 0 };
    let Some(Target::Player(p)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return 0;
    };
    game.player(p).hand.len() as i32
}

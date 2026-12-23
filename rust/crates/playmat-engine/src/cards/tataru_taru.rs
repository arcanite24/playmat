//! Tataru Taru: "When Tataru Taru enters, you draw a card and target opponent may draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TataruTaru.TataruTaruEffect", apply),
    Handler::condition("TataruTaru.TataruTaruCondition", not_that_players_turn),
];

/// True when the opponent who drew is not the active player ("if it isn't that player's turn").
fn not_that_players_turn(game: &Game, you: Seat, _source: ObjId) -> bool {
    let item = game.checking_item.as_ref().or(game.resolving_item.as_ref());
    let drawer = item.and_then(|i| {
        i.targets.first()?.first().and_then(|t| if let Target::Player(p) = *t { Some(p) } else { None })
    });
    match (drawer, game.active) {
        (Some(p), Some(active)) => p != active,
        (None, Some(active)) => active == you,
        _ => false,
    }
}

/// Asks the targeted opponent whether to draw a card, and draws one if they accept.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    if choose_use(game, d, player, "Draw a card?")? {
        draw(game, player, 1);
    }
    Some(())
}

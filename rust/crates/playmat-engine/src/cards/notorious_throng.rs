//! Notorious Throng: "Create X 1/1 black Faerie Rogue creature tokens with flying, where X is the damage dealt to
//! your opponents this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("NotoriousThrong.NotoriousThrongEffect", apply).tokens(&["FaerieRogueToken"])];

/// Sums all damage dealt to the controller's opponents this turn and creates that many Faerie Rogue tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps = game.opponents_of(you);
    let total: i32 = game
        .watch
        .damage
        .iter()
        .filter_map(|seen| match seen.to {
            Target::Player(p) if opps.contains(&p) => Some(seen.amount.max(0)),
            _ => None,
        })
        .sum();
    if total > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, total);
        }
    }
    Some(())
}

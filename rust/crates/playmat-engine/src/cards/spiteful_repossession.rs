//! Spiteful Repossession: "Spiteful Repossession deals damage to each opponent who controls more lands than you
//! equal to the difference. Then create a number of Treasure tokens equal to the damage dealt this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("SpitefulRepossession.SpitefulRepossessionEffect", apply).tokens(&["TreasureToken"])];

/// Deals damage to each opponent who controls more lands than the controller equal to the difference, then creates
/// that many Treasure tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let my_lands = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == you && game.has_type(o, CardType::Land))
        .count() as i32;
    let mut damage_dealt = 0;
    for opp in game.opponents_of(you) {
        let opp_lands = game
            .battlefield
            .iter()
            .filter(|&&o| game.obj(o).controller == opp && game.has_type(o, CardType::Land))
            .count() as i32;
        if opp_lands > my_lands {
            damage_dealt += deal_damage(game, src, Target::Player(opp), opp_lands - my_lands, false);
        }
    }
    if damage_dealt > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], damage_dealt);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

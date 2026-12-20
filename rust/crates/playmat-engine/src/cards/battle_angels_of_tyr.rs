//! Battle Angels of Tyr: "Whenever Battle Angels of Tyr deals combat damage to a player, draw a card if that player
//! has more cards in hand than each other player. Then you create a Treasure token if that player controls more lands
//! than each other player. Then you gain 3 life if that player has more life than each other player."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("BattleAngelsOfTyr.BattleAngelsOfTyrEffect", apply).tokens(&["TreasureToken"])];

/// compares the damaged player's hand size, land count, and life total against every other living player
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let others: Vec<Seat> =
        game.living_seats().into_iter().filter(|&s| s != target_player).collect();

    let target_hand = game.player(target_player).hand.len();
    if others.iter().all(|&s| target_hand > game.player(s).hand.len()) {
        draw(game, you, 1);
    }

    let count_lands = |g: &Game, seat: Seat| -> usize {
        g.battlefield
            .iter()
            .filter(|&&id| !g.obj(id).phased_out && g.obj(id).controller == seat && g.has_type(id, CardType::Land))
            .count()
    };
    let target_lands = count_lands(game, target_player);
    if others.iter().all(|&s| target_lands > count_lands(game, s)) {
        cx.create_tokens(game, d, &cx.tokens[0], 1);
    }

    let target_life = game.player(target_player).life;
    if others.iter().all(|&s| target_life > game.player(s).life) {
        gain_life(game, you, 3);
    }

    Some(())
}

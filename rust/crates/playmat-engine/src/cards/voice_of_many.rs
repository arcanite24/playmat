//! Voice of Many: "When Voice of Many enters, draw a card for each opponent who controls fewer creatures than you
//! do."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VoiceOfMany.VoiceOfManyEffect", apply)];

/// Counts creatures controlled by the controller and draws a card for each opponent who controls fewer.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count_creatures = |seat: Seat| {
        game.battlefield
            .iter()
            .filter(|&&id| {
                !game.obj(id).phased_out
                    && game.obj(id).controller == seat
                    && game.has_type(id, CardType::Creature)
            })
            .count()
    };
    let my_count = count_creatures(you);
    let to_draw = game
        .opponents_of(you)
        .into_iter()
        .filter(|&opp| !game.player(opp).lost && count_creatures(opp) < my_count)
        .count();
    if to_draw > 0 {
        draw(game, you, to_draw);
    }
    Some(())
}

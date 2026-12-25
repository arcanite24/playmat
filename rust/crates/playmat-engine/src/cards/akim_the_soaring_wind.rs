//! Akim, the Soaring Wind: "Flying.
//! Whenever you create one or more tokens for the first time each turn, create a 1/1 white Bird creature token with
//! flying.
//! {3}{U}{R}{W}: Creature tokens you control gain double strike until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("AkimTheSoaringWind.AkimTheSoaringWindCondition", first_token_this_turn),
    Handler::trigger(
        "AkimTheSoaringWind.AkimTheSoaringTokenAbility",
        "new TokenCreatedTriggeredAbility(new CreateTokenEffect(new BirdToken()), StaticFilters.FILTER_PERMANENT_TOKEN, TargetController.YOU)",
        is_first_token,
    ),
];

fn tokens_created_this_turn(game: &Game, you: Seat) -> usize {
    game.watch
        .entered_permanents
        .iter()
        .filter(|&&(id, _, controller)| {
            controller == you && {
                let o = game.obj(id);
                o.token && o.entered_from != Some(Zone::Stack)
            }
        })
        .count()
}

fn first_token_this_turn(game: &Game, you: Seat, _source: ObjId) -> bool {
    tokens_created_this_turn(game, you) == 1
}

fn is_first_token(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability && r.from_delayed == item.from_delayed)
    {
        return true;
    }
    tokens_created_this_turn(game, item.controller) == 1
}

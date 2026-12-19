//! Jerren, Corrupted Bishop: "Whenever Jerren, Corrupted Bishop enters or another nontoken Human you control dies,
//! you lose 1 life and create a 1/1 white Human creature token.
//! {2}: Target Human you control gains lifelink until end of turn.
//! At the beginning of your end step, if you have exactly 13 life, you may pay {4}{B}{B}. If you do, transform Jerren,
//! Corrupted Bishop."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("JerrenCorruptedBishop.JerrenCorruptedBishopCondition", exactly_13_life),
    Handler::trigger(
        "JerrenCorruptedBishop.JerrenCorruptedBishopTriggeredAbility",
        "new OrTriggeredAbility(Zone.BATTLEFIELD, new JerrenCorruptedBishopEffect(), new EntersBattlefieldTriggeredAbility(null), new DiesCreatureTriggeredAbility(null, false, StaticFilters.FILTER_PERMANENT))",
        enters_or_other_nontoken_human_dies,
    ),
    Handler::effect("JerrenCorruptedBishop.JerrenCorruptedBishopEffect", lose_life_and_make_human)
        .tokens(&["HumanToken"]),
];

/// True when the controller has exactly 13 life.
fn exactly_13_life(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).life == 13
}

/// Triggers when this permanent enters the battlefield, or when another nontoken Human permanent you control dies.
/// No intervening-if clause, so resolution always proceeds once on the stack.
fn enters_or_other_nontoken_human_dies(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    match item.died {
        None => true,
        Some((died, died_controller)) => {
            died != item.card
                && died_controller == item.controller
                && !game.obj(died).token
                && game.has_subtype(died, "Human")
        }
    }
}

/// You lose 1 life and create a 1/1 white Human creature token.
fn lose_life_and_make_human(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    cx.run(game, d, &[EffectDef::LoseLifeSourceControllerEffect { amount: Amount::Fixed(1) }]);
    if d.stopped() {
        return None;
    }
    if let Some(tok) = cx.tokens.first() {
        cx.create_tokens(game, d, tok, 1);
    }
    if d.stopped() {
        return None;
    }
    Some(())
}

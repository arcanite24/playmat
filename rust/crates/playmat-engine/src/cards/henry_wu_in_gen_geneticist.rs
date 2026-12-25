//! Henry Wu, InGen Geneticist: "Whenever a creature you control exploits a non-Human creature, draw a card. If the
//! exploited creature had power 3 or greater, create a Treasure token."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "HenryWuInGenGeneticist.HenryWuInGenGeneticistTriggeredAbility",
        "new ExploitedCreatureAnyTriggeredAbility(new DrawCardSourceControllerEffect(1))",
        yours_exploits_nonhuman,
    ),
    Handler::effect("HenryWuInGenGeneticist.HenryWuInGenGeneticistEffect", maybe_treasure)
        .tokens(&["TreasureToken"]),
];

fn yours_exploits_nonhuman(game: &Game, item: &StackItem) -> bool {
    let same = |r: &StackItem| r.card == item.card && r.ability == item.ability;
    if game.checking_item.as_ref().is_some_and(same) || game.resolving_item.as_ref().is_some_and(same) {
        return true;
    }
    let (Some(exploiter), Some(exploited)) = (item.entering, item.sacrificed_permanent) else { return false };
    game.has_type(exploiter, CardType::Creature)
        && game.obj(exploiter).controller == item.controller
        && game.has_type(exploited, CardType::Creature)
        && !game.has_subtype(exploited, "Human")
}

fn maybe_treasure(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(exploited) = cx.item.sacrificed_permanent else { return Some(()) };
    let o = game.obj(exploited);
    let power = o.power_lki.unwrap_or_else(|| game.power_toughness(exploited).0);
    if power >= 3 {
        if let Some(tok) = cx.tokens.first() {
            cx.create_tokens(game, d, tok, 1);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}

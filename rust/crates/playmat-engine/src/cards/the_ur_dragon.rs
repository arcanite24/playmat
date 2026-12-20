//! The Ur-Dragon: "Eminence: As long as The Ur-Dragon is in the command zone or on the battlefield, other Dragon
//! spells you cast cost {1} less to cast. Flying. Whenever one or more Dragons you control attack, draw that many
//! cards, then you may put a permanent card from your hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TheUrDragon.TheUrDragonTriggeredAbility",
        "new AttacksWithCreaturesTriggeredAbility(Zone.BATTLEFIELD, new TheUrDragonEffect(), 1, new FilterControlledPermanent(SubType.DRAGON, \"Dragon you control\"), true, false)",
        any_batch,
    ),
    Handler::effect("TheUrDragon.TheUrDragonEffect", draw_and_put),
];

/// Draws a card for each Dragon you attacked with (captured by the trigger's target pointer when attackers were
/// declared), then optionally puts a permanent card from your hand onto the battlefield.
fn draw_and_put(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let count = cx.item.targets.first().map_or(0, |ts| ts.len()) as i32;
    let mut effects = Vec::new();
    if count > 0 {
        effects.push(EffectDef::DrawCardSourceControllerEffect { amount: Amount::Fixed(count) });
    }
    effects.push(EffectDef::PutCardFromHandOntoBattlefieldEffect {
        filter: Filter::of(vec![Pred::PermanentCard]),
        tapped: false,
        attacking: false,
    });
    cx.run(game, d, &effects);
    Some(())
}

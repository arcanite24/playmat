//! Torment of Scarabs: "Enchant player. At the beginning of enchanted player's upkeep, that player loses 3 life unless
//! they sacrifice a nonland permanent or discard a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "TormentOfScarabs.DoUnlessTargetPlayerOrTargetsControllerPaysEffect",
    apply,
)
.effects(&["new LoseLifeTargetEffect(3)"])
.filters(&["StaticFilters.FILTER_PERMANENT_NON_LAND"])];

/// `DoUnlessTargetPlayerOrTargetsControllerPaysEffect(lose 3 life, OrCost(sacrifice a nonland permanent, discard a
/// card), prompt)`: when the enchanted player can pay either cost, they are asked whether to prevent the life loss.
/// If both are payable, `OrCost.pay` asks which to pay (yes: sacrifice, no: discard). Otherwise they lose 3 life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let sacrifice = CostDef::SacrificeTargetCost { filter: cx.filters[0].clone(), amount: 1 };
    let discard = CostDef::DiscardCardCost { filter: Filter::default(), amount: 1, different_names: false, random: false };
    let usable: Vec<&CostDef> =
        [&sacrifice, &discard].into_iter().filter(|c| can_pay_cost(game, player, src, c)).collect();
    let mut paid = false;
    if !usable.is_empty()
        && choose_use(game, d, player, "Sacrifice a nonland permanent or discard a card to prevent losing 3 life?")?
    {
        let cost = if usable.len() == 2 {
            if choose_use(game, d, player, "Sacrifice a nonland permanent or discard a card?")? {
                usable[0]
            } else {
                usable[1]
            }
        } else {
            usable[0]
        };
        paid = pay_cost(game, d, player, src, cost);
        if d.stopped() {
            return None;
        }
    }
    if !paid {
        cx.run_on(game, d, &cx.effects[..1], vec![Target::Player(player)]);
    }
    Some(())
}

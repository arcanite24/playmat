//! `ExileSourceUnlessPaysEffect(cost)`: "exile {this} unless you <cost>" (Body Snatcher,
//! Demonlord of Ashmouth).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExileSourceUnlessPaysEffect", apply)
    .args(&["one_of:new DiscardTargetCost(new TargetCardInHand(StaticFilters.FILTER_CARD_CREATURE_A))|new SacrificeTargetCost(StaticFilters.FILTER_CONTROLLED_ANOTHER_CREATURE)"])
    .filters(&[
        "StaticFilters.FILTER_CARD_CREATURE_A",
        "StaticFilters.FILTER_CONTROLLED_ANOTHER_CREATURE",
    ])];

/// Offers to pay the cost to keep the source permanent on the battlefield; otherwise exiles it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let name = game.obj(src).name().to_string();
    let paid = match cx.args.first().map(|a| a.as_str()) {
        Some("new DiscardTargetCost(new TargetCardInHand(StaticFilters.FILTER_CARD_CREATURE_A))") => {
            let Some(filter) = cx.filters.first() else { return Some(()) };
            let cost = CostDef::DiscardCardCost {
                filter: filter.clone(),
                amount: 1,
                different_names: false,
                random: false,
            };
            let msg = format!("Discard a creature card to keep {name} (otherwise exile it)?");
            can_pay_cost(game, you, src, &cost)
                && choose_use(game, d, you, &msg)?
                && pay_cost(game, d, you, src, &cost)
        }
        Some("new SacrificeTargetCost(StaticFilters.FILTER_CONTROLLED_ANOTHER_CREATURE)") => {
            let Some(filter) = cx.filters.get(1) else { return Some(()) };
            let cost = CostDef::SacrificeTargetCost { filter: filter.clone(), amount: 1 };
            let msg = format!("Sacrifice another creature to keep {name} (otherwise exile it)?");
            can_pay_cost(game, you, src, &cost)
                && choose_use(game, d, you, &msg)?
                && pay_cost(game, d, you, src, &cost)
        }
        _ => return Some(()),
    };
    if paid {
        return Some(());
    }
    if d.stopped() {
        return None;
    }
    if cx.source_on_battlefield(game) {
        game.move_to(src, Zone::Exile);
    }
    Some(())
}

//! Forbidden Ritual: "Sacrifice a nontoken permanent. If you do, target opponent loses 2 life unless that player
//! sacrifices a permanent or discards a card. You may repeat this process any number of times."

use super::*;
use crate::card::CostDef;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ForbiddenRitual.ForbiddenRitualEffect", apply).filters(&["StaticFilters.FILTER_PERMANENT"]),
];

/// Repeats sacrificing a nontoken permanent and forcing the target opponent to sacrifice a permanent, discard a card,
/// or lose 2 life until the controller chooses to stop.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let perm_filter = cx.filters.first()?.clone();
    loop {
        let nontoken: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|o| game.obj(*o).controller == you && !game.obj(*o).token)
            .collect();
        if !nontoken.is_empty() {
            let chosen = choose_cards_with(game, d, you, &nontoken, &nontoken, 1, 1, "sacrifice", true)?;
            if let Some(&perm) = chosen.first() {
                if game.obj(perm).zone == Zone::Battlefield {
                    let zcc = game.obj(perm).zcc;
                    sacrifice(game, perm);
                    if game.obj(perm).zone != Zone::Battlefield || game.obj(perm).zcc != zcc {
                        let or_cost = CostDef::OrCost {
                            costs: vec![
                                CostDef::SacrificeTargetCost { filter: perm_filter.clone(), amount: 1 },
                                CostDef::DiscardCardCost {
                                    filter: Filter::default(),
                                    amount: 1,
                                    different_names: false,
                                    random: false,
                                },
                            ],
                        };
                        let paid = can_pay_cost(game, opp, src, &or_cost)
                            && choose_use(
                                game,
                                d,
                                opp,
                                "Sacrifice a permanent or discard a card? (Otherwise you lose 2 life.)",
                            )?
                            && pay_cost(game, d, opp, src, &or_cost);
                        if d.stopped() {
                            return None;
                        }
                        if !paid {
                            lose_life(game, opp, 2);
                        }
                    }
                }
            }
        }
        if game.over || game.player(you).lost {
            break;
        }
        if !choose_use(game, d, you, "Repeat this process? (Sacrifice another nontoken permanent?)")? {
            break;
        }
    }
    Some(())
}

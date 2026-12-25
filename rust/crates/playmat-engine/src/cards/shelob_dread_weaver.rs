//! Shelob, Dread Weaver: "Whenever a nontoken creature an opponent controls dies, exile it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ShelobDreadWeaver.ShelobDreadWeaverExileEffect", apply),
    Handler::pay_cost("ShelobDreadWeaver.ShelobDreadWeaverCost", can_pay, pay),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let cards = cx.objs(0);
    if cards.is_empty() {
        return Some(());
    }
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some(cx.source);
            game.exiled_for_source.push((cx.source.0, cx.source.1, c));
        }
    }
    Some(())
}

/// Creature cards currently in exile linked to this Shelob, Dread Weaver.
fn linked_creatures(game: &Game, source: ObjId) -> Vec<ObjId> {
    let zcc = game.obj(source).zcc;
    game.exile
        .iter()
        .copied()
        .filter(|&c| game.obj(c).exiled_with == Some((source, zcc)) && game.obj(c).def.is(CardType::Creature))
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !linked_creatures(game, cx.source).is_empty()
}

/// Puts a chosen creature card exiled with Shelob into its owner's graveyard.
fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let cards = linked_creatures(game, cx.source);
    if cards.is_empty() {
        return Some(false);
    }
    let rule = cost_source_rule(game, cx.source);
    let chosen = choose_cards(game, d, cx.seat, &cards, &cards, 1, 1, &rule)?;
    let Some(&card) = chosen.first() else {
        return Some(false);
    };
    if game.obj(card).zone != Zone::Exile {
        return Some(false);
    }
    game.move_to(card, Zone::Graveyard);
    Some(game.obj(card).zone == Zone::Graveyard)
}

//! Storm Elemental: "Flying. {U}, Exile the top card of your library: Tap target creature with flying. {U}, Exile the
//! top card of your library: If the exiled card is a snow land, Storm Elemental gets +1/+1 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("StormElemental.ExileTopCardLibraryCost", can_pay, pay),
    Handler::effect("StormElemental.StormElementalEffect", apply),
];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !game.player(cx.seat).library.is_empty()
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let Some(card) = game.player(cx.seat).library.first().copied() else {
        return Some(false);
    };
    game.move_to(card, Zone::Exile);
    if let Some(top) = Arc::make_mut(&mut game.stack).last_mut().filter(|t| t.card == cx.source) {
        top.cost_exiled.push(card);
    }
    Some(true)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(&card) = cx.item.cost_exiled.first() else {
        return Some(());
    };
    if game.obj(card).def.is(CardType::Land) && game.is_snow(card) {
        let boost = EffectDef::BoostSourceEffect {
            power: crate::card::Amount::Fixed(1),
            toughness: crate::card::Amount::Fixed(1),
            duration: crate::card::Duration::EndOfTurn,
        };
        cx.run(game, d, &[boost]);
    }
    Some(())
}

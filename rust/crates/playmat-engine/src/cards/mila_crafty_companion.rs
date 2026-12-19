//! Mila, Crafty Companion // Lukka, Wayward Bonder:
//! - Mila: "Whenever an opponent attacks one or more planeswalkers you control, put a loyalty counter on each
//!   planeswalker you control. Whenever a permanent you control becomes the target of a spell or ability an opponent
//!   controls, you may draw a card."
//! - Lukka: "+1: You may discard a card. If you do, draw a card. If a creature card was discarded this way, draw two
//!   cards instead. -2: Return target creature card from your graveyard to the battlefield. It gains haste. Exile it
//!   at the beginning of your next upkeep. -7: You get an emblem with 'Whenever a creature you control enters, it deals
//!   damage equal to its power to any target.'"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "MilaCraftyCompanion.MilaCraftyCompanionTriggeredAbility",
        "new AureliaTheLawAboveTriggeredAbility(new AddCountersAllEffect(CounterType.LOYALTY.createInstance(), StaticFilters.FILTER_CONTROLLED_PERMANENT_PLANESWALKER), 1)",
        opponent_attacks_planeswalker,
    ),
    Handler::effect("MilaCraftyCompanion.LukkaWaywardBonderDiscardEffect", discard_and_draw),
    Handler::effect("MilaCraftyCompanion.LukkaWaywardBonderReturnEffect", return_with_haste_and_exile),
    Handler::effect("LukkaWaywardBonderEmblem.LukkaWaywardBonderEmblemEffect", emblem_damage),
];

/// `DECLARED_ATTACKERS` where at least one attacker controlled by an opponent is attacking a planeswalker you control.
/// No intervening-if clause, so returns `true` on resolution.
fn opponent_attacks_planeswalker(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let you = item.controller;
    attackers(game).iter().any(|&a| {
        let o = game.obj(a);
        o.controller != you
            && o.attacking_pw.is_some_and(|(pw, zcc)| {
                let p = game.obj(pw);
                p.zone == Zone::Battlefield
                    && p.zcc == zcc
                    && game.has_type(pw, CardType::Planeswalker)
                    && p.controller == you
            })
    })
}

/// "+1: You may discard a card. If you do, draw a card. If a creature card was discarded this way, draw two cards
/// instead."
fn discard_and_draw(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards_rounds(game, d, you, &hand, 0, 1)?;
    let Some(&card) = chosen.first() else { return Some(()) };
    let is_creature = game.obj(card).def.is(CardType::Creature);
    discard_card(game, you, card);
    game.discarded_cards();
    draw(game, you, if is_creature { 2 } else { 1 });
    Some(())
}

/// "-2: Return target creature card from your graveyard to the battlefield. It gains haste. Exile it at the beginning
/// of your next upkeep."
fn return_with_haste_and_exile(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    grant(game, card, &AbilityDef::HasteAbility);
    let delayed = Delayed {
        rule: "Exile it at the beginning of your next upkeep.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ExileTargetEffect],
        source_zcc: cx.source.1,
        fixed: vec![(card, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_first_upkeep.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

/// Lukka's emblem: the entering creature deals damage equal to its power (or LKI power) to any target.
fn emblem_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(entered) = cx.item.entering else { return Some(()) };
    let mut power = game.power_toughness(entered).0;
    if game.obj(entered).zone != Zone::Battlefield {
        let lki = |name: &str| {
            game.obj(entered).lki_counters.iter().filter(|(n, _)| n == name).map(|(_, k)| *k).sum::<i32>()
        };
        power += lki("+1/+1") - lki("-1/-1");
    }
    if power < 1 {
        return Some(());
    }
    if let Some(t) = cx.target(0) {
        deal_damage(game, entered, t, power, false);
    }
    Some(())
}

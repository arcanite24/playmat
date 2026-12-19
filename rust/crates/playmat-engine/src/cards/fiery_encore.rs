//! Fiery Encore: "Discard a card, then draw a card. When you discard a nonland card this way, Fiery Encore deals
//! damage equal to that card's mana value to target creature or planeswalker. Storm"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FieryEncore.FieryEncoreEffect", apply)];

/// Discards a card (if hand is non-empty), draws a card, and fires the reflexive damage trigger if a nonland card was
/// discarded.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let hand = game.player(controller).hand.clone();
    let discarded = if hand.is_empty() {
        None
    } else if hand.len() == 1 {
        let c = hand[0];
        discard_card(game, controller, c);
        game.discarded_cards();
        Some(c)
    } else {
        let chosen = choose_cards(game, d, controller, &hand, &hand, 1, 1, &item_rule(game, cx.item))?;
        let c = chosen.first().copied();
        if let Some(id) = c {
            discard_card(game, controller, id);
            game.discarded_cards();
        }
        c
    };
    dredge_or_draw(game, d, controller, 1);
    if d.stopped() {
        return None;
    }
    let Some(c) = discarded else {
        return Some(());
    };
    if game.obj(c).def.is(CardType::Land) {
        return Some(());
    }
    let mv = game.obj(c).def.mana_value() as i32;
    let target = TargetDef::TargetPermanent {
        filter: Filter::of(vec![Pred::Or {
            xs: vec![Pred::Type { t: CardType::Creature }, Pred::Type { t: CardType::Planeswalker }],
        }]),
        min: 1,
        max: 1,
        distribute: None,
        x_count: false,
        count: None,
    };
    let delayed = Delayed {
        rule: "When you discard a nonland card this way, {this} deals damage equal to that card's mana value to target creature or planeswalker.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::DamageTargetEffect { amount: Amount::Fixed(mv) }],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), controller) });
    Some(())
}

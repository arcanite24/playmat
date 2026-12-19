//! Summon: Kujata: "III - Fire: Discard a card, then draw two cards. When you discard a card this way, this creature
//! deals damage equal to that card's mana value to each opponent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SummonKujata.SummonKujataEffect", apply)];

/// Discards a card, draws two cards, and if a card was discarded fires a reflexive trigger dealing damage equal to
/// that card's mana value to each opponent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let discarded = discard(game, d, you, 1);
    if d.stopped() {
        return None;
    }
    draw(game, you, 2);
    if let Some(&card) = discarded.first() {
        let mv = game.obj(card).def.mana_value() as i32;
        let dmg = EffectDef::DamagePlayersEffect {
            amount: Amount::Fixed(mv),
            controller: "opponent".into(),
        };
        let delayed = Delayed {
            rule: format!("{{this}} deals {mv} damage to each opponent."),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![dmg],
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.pending.push(StackItem {
            delayed: Some(Arc::new(delayed)),
            ..StackItem::spell(cx.source_id(), you)
        });
    }
    Some(())
}

//! Ria Ivor, Bane of Bladehold: "Battle cry. At the beginning of combat on your turn, the next time target
//! creature would deal combat damage to one or more players this combat, prevent that damage. If damage is
//! prevented this way, create that many 1/1 colorless Phyrexian Mite artifact creature tokens with toxic 1 and
//! 'This creature can't block.'"

use super::*;
use crate::card::TokenDef;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "RiaIvorBaneOfBladehold.RiaIvorBaneOfBladeholdEffect",
    &[EventType::DamagePlayer],
    applies,
    replace_d,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, true)
        && ev.kind == EventType::DamagePlayer
        && cx.left(game, 1) > 0
        && cx.target_obj(game, 0).is_some_and(|t| game.obj(t).zone == Zone::Battlefield && ev.source == Some(t))
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let prevented = cx.prevent(ev, i32::MAX);
    cx.set_left(game, 0);
    if prevented > 0 {
        let token = TokenDef {
            name: "Phyrexian Mite Token".into(),
            class: "mage.game.permanent.token.PhyrexianMiteToken".into(),
            types: vec![CardType::Artifact, CardType::Creature],
            subtypes: vec!["Phyrexian".into(), "Mite".into()],
            power: 1,
            toughness: 1,
            abilities: vec![
                AbilityDef::ToxicAbility { amount: 1, rule: "toxic 1".into() },
                AbilityDef::CantBlockAbility,
            ],
            ..Default::default()
        };
        let eff = EffectDef::CreateTokenEffect {
            token,
            amount: Amount::Fixed(prevented),
            tapped_and_attacking: false,
            tapped: false,
            attacking: false,
            sacrifice_at_end_of_combat: false,
            sacrifice_at_next_end_step: false,
            haste_until_end_of_turn: false,
            also: None,
            additional_tokens: Vec::new(),
            attach_source: None,
        };
        let item = StackItem::spell(cx.source, cx.controller);
        let zcc = game.obj(cx.source).zcc;
        apply_each_effect(game, d, &item, &[eff], &[], (cx.source, zcc));
        if d.stopped() {
            return None;
        }
    }
    Some(true)
}

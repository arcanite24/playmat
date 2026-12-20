//! Sith Magic: "Hate - At the beginning of each combat, if an opponent lost life from a source
//! other than combat damage this turn, you may return target creature card from a graveyard to the
//! battlefield under your control. It gains lifelink and haste. Exile it at the beginning of the
//! next end step or if it would leave the battlefield."

use super::*;
use crate::state::{Delayed, ResolvedStatic};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SithMagic.SithMagicEffect", apply),
    Handler::replacement(
        "SithMagic.SithMagicReplacementEffect",
        &[EventType::ZoneChange],
        leaves_applies,
        leaves_replace,
    ),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    enter_battlefield(game, d, card, you, false);
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    {
        let grants = Arc::make_mut(&mut game.grants);
        grants.push(Grant {
            target: card,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: false,
            until_turn_of: None,
        });
        grants.push(Grant {
            target: card,
            zcc,
            ability: AbilityDef::LifelinkAbility,
            until_end_of_turn: false,
            until_turn_of: None,
        });
    }
    let delayed = Delayed {
        rule: "At the beginning of the next end step, exile that permanent.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ExileTargetEffect],
        source_zcc: cx.source.1,
        fixed: vec![(card, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    if let Ok(effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardStatic",
        "handler": "SithMagic.SithMagicReplacementEffect"
    })) {
        let timestamp = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect,
            source: cx.source_id(),
            controller: you,
            timestamp,
            targets: vec![(Target::Obj(card), zcc)],
            until_turn_of: None,
            lasting: false,
        });
    }
    Some(())
}

fn leaves_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.target_obj(game, 0).is_some_and(|t| ev.target == Some(t))
        && ev.from == Some(Zone::Battlefield)
        && ev.to != Some(Zone::Exile)
}

fn leaves_replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    false
}

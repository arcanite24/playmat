//! Jailbreak: "Return target permanent card in an opponent's graveyard to the battlefield under their control. When
//! that permanent enters, return up to one target permanent card with equal or lesser mana value from your graveyard
//! to the battlefield."

use super::*;
use crate::card::{Cmp, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("Jailbreak.JailbreakEffect", apply)];

/// Returns the targeted permanent card from an opponent's graveyard to the battlefield under its owner's control; if
/// it enters, fires the reflexive trigger targeting up to one permanent card with equal or lesser mana value in your
/// graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let owner = game.obj(card).owner;
    let mv = game.obj(card).def.mana_value() as i32;
    put_onto_battlefield(game, d, card, owner);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let filter = Filter(vec![
        Pred::PermanentCard,
        Pred::Owner { who: "you".into() },
        Pred::Mv { cmp: Cmp::FewerThan, n: mv + 1 },
    ]);
    let target = TargetDef::TargetCardInGraveyard {
        filter,
        min: 0,
        max: 1,
        single: false,
        max_x: false,
        x_count: false,
        count: None,
        permanents: None,
        exiled: None,
    };
    let e: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "ReturnFromGraveyardToBattlefieldTargetEffect"}))
            .ok()?;
    let delayed = Delayed {
        rule: "When that permanent enters the battlefield, return up to one target permanent card with equal or lesser mana value from your graveyard to the battlefield.."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![e],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

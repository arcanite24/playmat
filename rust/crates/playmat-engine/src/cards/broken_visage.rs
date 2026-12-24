//! Broken Visage: "Destroy target nonartifact attacking creature. It can't be regenerated. Create a black Spirit
//! creature token. Its power is equal to that creature's power and its toughness is equal to that creature's
//! toughness. Sacrifice the token at the beginning of the next end step."

use super::*;
use crate::card::{Amount, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("BrokenVisage.BrokenVisageEffect", apply)];

/// Destroys the targeted nonartifact attacking creature (no regeneration), creates a black Spirit token with its
/// power and toughness, and schedules sacrificing the token at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    let (power, toughness) = if game.obj(target).zone == Zone::Battlefield {
        game.power_toughness(target)
    } else {
        let o = game.obj(target);
        (
            o.power_lki.unwrap_or(o.def.power),
            o.toughness_lki.unwrap_or(o.def.toughness),
        )
    };
    if game.obj(target).zone == Zone::Battlefield {
        destroy_with(game, target, false);
    }
    let token = TokenDef {
        name: "Spirit Token".into(),
        class: "mage.game.permanent.token.BrokenVisageSpiritToken".into(),
        types: vec![CardType::Creature],
        colors: vec![Color::B],
        subtypes: vec!["Spirit".into()],
        power,
        toughness,
        ..Default::default()
    };
    let before = game.objs.len();
    let e = EffectDef::CreateTokenEffect {
        token,
        amount: Amount::Fixed(1),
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
    cx.run(game, d, &[e]);
    if d.stopped() {
        return None;
    }
    let made: Vec<(ObjId, u32)> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|&id| game.obj(id).token && game.obj(id).zone == Zone::Battlefield)
        .map(|id| (id, game.obj(id).zcc))
        .collect();
    if !made.is_empty() {
        let delayed = Delayed {
            rule: "At the beginning of the next end step, Sacrifice the token at the beginning of the next end step.".into(),
            sacrifice: made,
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}

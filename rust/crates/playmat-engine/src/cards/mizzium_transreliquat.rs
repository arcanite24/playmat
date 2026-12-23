//! Mizzium Transreliquat: "{3}: Mizzium Transreliquat becomes a copy of target artifact until end of turn.
//! {1}{U}{R}: Mizzium Transreliquat becomes a copy of target artifact, except it has this ability."

use super::*;
use crate::card::{CostDef, Filter, Pred, TargetDef};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MizziumTransreliquat.MizziumTransreliquatCopyEffect", apply_eot),
    Handler::effect("MizziumTransreliquat.MizziumTransreliquatCopyAndGainAbilityEffect", apply_perm),
];

/// Makes Mizzium Transreliquat a copy of the targeted artifact until end of turn.
fn apply_eot(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let Some(of) = cx.obj(0) else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) || game.obj(of).zone != Zone::Battlefield {
        return Some(());
    }
    let copy = game.obj(of).copiable();
    become_copy_until_end_of_turn(game, src, copy);
    Some(())
}

/// Makes Mizzium Transreliquat a copy of the targeted artifact permanently, keeping the {1}{U}{R} copy ability.
fn apply_perm(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let Some(of) = cx.obj(0) else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) || game.obj(of).zone != Zone::Battlefield {
        return Some(());
    }
    let mut copy = game.obj(of).copiable();
    let handler: EffectHandler =
        serde_json::from_value(serde_json::json!("MizziumTransreliquat.MizziumTransreliquatCopyAndGainAbilityEffect"))
            .ok()?;
    let self_ability = AbilityDef::SimpleActivatedAbility {
        effects: vec![EffectDef::CardEffect {
            handler,
            args: Vec::new(),
            tokens: Vec::new(),
            effects: Vec::new(),
            filters: Vec::new(),
        }],
        cost: vec![CostDef::ManaCost { cost: "{1}{U}{R}".into() }],
        targets: vec![TargetDef::TargetPermanent {
            filter: Filter(vec![Pred::Type { t: CardType::Artifact }]),
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        rule: "{1}{U}{R}: {this} becomes a copy of target artifact, except it has this ability.".into(),
        min_x: 0,
        cant_be_copied: false,
        modes: Vec::new(),
        mode_count: None,
        may_activate: None,
    };
    let copy_def = Arc::make_mut(&mut copy);
    copy_def.abilities.push(self_ability);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}

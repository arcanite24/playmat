//! Norritt: "{T}: Choose target non-Wall creature the active player has controlled continuously since the beginning
//! of the turn. That creature attacks this turn if able. If it doesn't, destroy it at the beginning of the next end
//! step. Activate this ability only before attackers are declared."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Norritt.NorrittDelayedDestroyEffect", schedule_destroy),
    Handler::effect("Norritt.DestroyIfDidntAttack", destroy_if_didnt_attack),
];

fn schedule_destroy(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    let effect = EffectDef::CardEffect {
        handler: serde_json::from_value(serde_json::json!("Norritt.DestroyIfDidntAttack")).ok()?,
        args: Vec::new(),
        tokens: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
    };
    let delayed = Delayed {
        rule: "Destroy that creature at the beginning of the next end step if it didn't attack this turn.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: vec![(target, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        ..StackItem::spell(cx.source_id(), cx.controller())
    });
    Some(())
}

fn destroy_if_didnt_attack(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    if !game.attacked_this_turn.contains(&(target, zcc)) {
        destroy_with(game, target, true);
    }
    Some(())
}

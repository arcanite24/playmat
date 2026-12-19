//! Gaze of the Gorgon: "Regenerate target creature. At this turn's next end of combat, destroy all creatures that
//! blocked or were blocked by it this turn."

use super::*;
use crate::state::Delayed;

const DELAYED_EFFECT: &str = "GazeOfTheGorgon.GazeOfTheGorgonEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GazeOfTheGorgon.GazeOfTheGorgonCreateDelayedTriggeredAbilityEffect", schedule),
    Handler::effect(DELAYED_EFFECT, destroy_blocked_or_blocking),
];

/// Registers an end-of-combat delayed trigger that destroys every creature that blocked or was blocked by the targeted
/// creature this turn.
fn schedule(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let target_zcc = game.obj(target).zcc;
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": DELAYED_EFFECT,
        "args": [target.0.to_string(), target_zcc.to_string()],
    }))
    .ok()?;
    let delayed = Delayed {
        rule: "At end of combat, ".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_end_of_combat
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}

/// Destroys all creatures on the battlefield (other than the saved creature itself) that blocked or were blocked by
/// the saved creature this turn according to `game.watch.blocks`.
fn destroy_blocked_or_blocking(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_id) = cx.args.first().and_then(|s| s.parse::<u32>().ok()).map(ObjId) else {
        return Some(());
    };
    let Some(target_zcc) = cx.args.get(1).and_then(|s| s.parse::<u32>().ok()) else {
        return Some(());
    };
    let target_ref = (target_id, target_zcc);
    let mut to_destroy: Vec<ObjId> = Vec::new();
    for creature in game.battlefield.iter().copied() {
        if creature == target_id || game.obj(creature).phased_out || !game.has_type(creature, CardType::Creature) {
            continue;
        }
        let c_ref = (creature, game.obj(creature).zcc);
        let interacted = game
            .watch
            .blocks
            .iter()
            .any(|&(blocker, attacker)| (blocker == c_ref && attacker == target_ref) || (blocker == target_ref && attacker == c_ref));
        if interacted {
            to_destroy.push(creature);
        }
    }
    for creature in to_destroy {
        destroy(game, creature);
    }
    Some(())
}

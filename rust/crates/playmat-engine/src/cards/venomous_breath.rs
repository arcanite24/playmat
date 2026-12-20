//! Venomous Breath: "Choose target creature. At this turn's next end of combat, destroy all creatures that blocked
//! or were blocked by it this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("VenomousBreath.VenomousBreathCreateDelayedTriggeredAbilityEffect", create_delayed),
    Handler::effect("VenomousBreath.VenomousBreathEffect", destroy_blocked),
];

/// Registers the end-of-combat delayed trigger remembering the targeted creature and its zone-change count.
fn create_delayed(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let zcc = game.obj(target).zcc;
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": "VenomousBreath.VenomousBreathEffect",
        "args": [target.0.to_string(), zcc.to_string()],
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

/// Destroys every creature on the battlefield that blocked or was blocked by the remembered creature this turn.
fn destroy_blocked(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let raw_id = cx.arg_int(0)? as u32;
    let target_zcc = cx.arg_int(1)? as u32;
    let target_ref = (ObjId(raw_id), target_zcc);
    let to_destroy: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&c| {
            if c == target_ref.0 || !game.has_type(c, CardType::Creature) {
                return false;
            }
            let c_ref = (c, game.obj(c).zcc);
            game.watch.blocks.iter().any(|&(b, a)| (b == c_ref && a == target_ref) || (b == target_ref && a == c_ref))
        })
        .collect();
    for creature in to_destroy {
        if game.obj(creature).zone == Zone::Battlefield {
            destroy(game, creature);
        }
    }
    Some(())
}

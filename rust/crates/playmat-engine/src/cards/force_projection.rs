//! Force Projection: "Create a token that's a copy of target creature you control, except it's an Illusion in
//! addition to its other types and gains \"When this creature becomes the target of a spell, sacrifice it.\" Scry 2."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ForceProjection.ForceProjectionEffect", apply)];

/// Creates a token copy of the targeted creature with the added subtype and spell-target sacrifice trigger.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    let o = game.obj(perm);
    if o.zone != Zone::Battlefield && o.lki_def.is_none() {
        return Some(());
    }
    let sacrifice_trigger = AbilityDef::TriggeredAbility {
        on: Trigger::BecomesTargetOfSpell {
            filter: Filter(Vec::new()),
            abilities: false,
            at_spell: false,
            first_time: false,
        },
        effects: vec![EffectDef::SacrificeSourceEffect],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: false,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: None,
        rule: "When {this} becomes the target of spell, sacrifice it.".into(),
    };
    token_copy_modified(game, d, perm, cx.controller(), 1, &|def| {
        // XMage's ForceProjection.java adds SubType.SPIRIT even though its text says Illusion.
        if !def.subtypes.iter().any(|s| s == "Spirit") {
            def.subtypes.push("Spirit".into());
        }
        def.abilities.push(sacrifice_trigger.clone());
    });
    if d.stopped() {
        return None;
    }
    Some(())
}

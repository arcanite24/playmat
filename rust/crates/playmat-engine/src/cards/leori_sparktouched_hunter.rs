//! Leori, Sparktouched Hunter: "Whenever Leori, Sparktouched Hunter deals combat damage to a player, choose a
//! planeswalker type. Until end of turn, whenever you activate an ability of a planeswalker of that type, copy that
//! ability. You may choose new targets for the copies."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LeoriSparktouchedHunter.LeoriSparktouchedHunterEffect", apply)];

/// Asks the controller to choose a planeswalker type and registers a delayed trigger until end of turn that copies
/// each loyalty ability activated from a planeswalker of that type.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let q = Query::Choice { message: "Choose a planeswalker type".into(), choices: Vec::new() };
    let sub_type = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if sub_type.is_empty() {
        return Some(());
    }
    if log::kept(game) {
        log::inform(game, format!("{} has chosen {sub_type}", log::player(you)));
    }
    let rule = "Whenever you activate an ability of a planeswalker of the chosen type, copy that ability. You may \
                choose new targets for the copies.";
    let ability: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "TriggeredAbility",
        "on": {
            "e": "loyalty_activated",
            "subtype": sub_type,
            "pointer": true,
        },
        "effects": [{
            "class": "CopyTargetSpellEffect",
            "keep_targets": false,
            "not_legendary": false,
            "abilities": true,
        }],
        "rule": rule,
    }))
    .expect("LeoriSparktouchedHunter delayed trigger");
    let mut def = (*game.obj(cx.source_id()).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(crate::state::DelayedTrigger {
        holder,
        source: cx.source,
        targets: Vec::new(),
        target_zcc: Vec::new(),
        end_of_turn: true,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: false,
    });
    Some(())
}

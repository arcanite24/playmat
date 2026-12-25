//! Legion's Initiative: "{R}{W}, Exile Legion's Initiative: Exile all creatures you control. At the beginning of the
//! next combat, return those cards to the battlefield under their owner's control and those creatures gain haste until
//! end of turn."

use super::*;

const RETURN: &str = "LegionsInitiative.LegionsInitiativeReturnFromExileEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("LegionsInitiative.LegionsInitiativeExileEffect", exile_all),
    Handler::effect("LegionsInitiative.LegionsInitiativeReturnFromExileEffect", return_all),
];

/// Exiles all creatures the controller controls and schedules a one-shot delayed trigger at the beginning of the next
/// combat to return those non-token cards under their owners' control with haste until end of turn.
fn exile_all(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    for creature in &creatures {
        if game.obj(*creature).zone == Zone::Battlefield {
            game.move_to(*creature, Zone::Exile);
        }
    }
    let mut targets: Vec<Target> = Vec::new();
    let mut zccs: Vec<u32> = Vec::new();
    for creature in creatures {
        let o = game.obj(creature);
        if o.zone == Zone::Exile && !o.token {
            targets.push(Target::Obj(creature));
            zccs.push(o.zcc);
        }
    }
    if targets.is_empty() {
        return Some(());
    }
    let rule = " At the beginning of the next combat, return those cards to the battlefield under their owner's \
                control and those creatures gain haste until end of turn";
    let ability: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "TriggeredAbility",
        "on": {
            "e": "step_begins",
            "step": "combat",
            "who": "any",
        },
        "effects": [{"class": "CardEffect", "handler": RETURN}],
        "rule": rule,
    }))
    .expect("LegionsInitiative delayed trigger");
    let mut def = (*game.obj(cx.source_id()).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(crate::state::DelayedTrigger {
        holder,
        source: cx.source,
        targets: vec![targets],
        target_zcc: vec![zccs],
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}

/// Returns the exiled non-token cards to the battlefield under their owners' control and grants them haste until end
/// of turn.
fn return_all(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    for card in cx.objs(0) {
        let o = game.obj(card);
        if o.zone == Zone::Exile && !o.token {
            let owner = o.owner;
            enter_battlefield(game, d, card, owner, false);
            if d.stopped() {
                return None;
            }
            if game.obj(card).zone == Zone::Battlefield {
                grant(game, card, &AbilityDef::HasteAbility);
            }
        }
    }
    Some(())
}

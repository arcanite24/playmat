//! Mysterio, Master of Illusion: "When Mysterio enters, create a 3/3 blue Illusion Villain creature token for each
//! nontoken Villain you control. Exile those tokens when Mysterio leaves the battlefield."

use super::*;
use crate::card::{Filter, Pred};

const IS_SOURCE_PRED: &str = "MysterioMasterOfIllusion.IsThisSource";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MysterioMasterOfIllusion.MysterioMasterOfIllusionEffect", apply)
        .tokens(&["IllusionVillainToken"]),
    Handler::predicate("MysterioMasterOfIllusion.IsThisSource", is_this_source),
];

/// Creates a 3/3 blue Illusion Villain creature token for each nontoken Villain you control, then (if Mysterio is
/// still on the battlefield) registers a leaves-the-battlefield delayed trigger that exiles those tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game
        .battlefield
        .iter()
        .filter(|id| {
            let o = game.obj(**id);
            o.controller == you && !o.token && game.has_subtype(**id, "Villain")
        })
        .count() as i32;
    let before = game.objs.len();
    if count > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], count);
        if d.stopped() {
            return None;
        }
    }
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let created: Vec<Target> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|id| game.obj(*id).token && game.obj(*id).zone == Zone::Battlefield)
        .map(Target::Obj)
        .collect();
    let handler = serde_json::from_value(serde_json::json!(IS_SOURCE_PRED)).ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::LeavesAll { filter: Filter::of(vec![Pred::Card { handler }]), to_hand: false },
        effects: vec![EffectDef::ExileTargetEffect],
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
        rule: "Exile those tokens when {this} leaves the battlefield.".into(),
    };
    create_delayed_trigger(game, cx.item, &ability, &[created], cx.source, false, false, true);
    Some(())
}

/// Checks whether the leaving permanent is the exact `(ObjId, zcc)` Mysterio source saved on `src`'s delayed trigger.
fn is_this_source(game: &Game, _you: Seat, src: Option<ObjId>, id: ObjId) -> bool {
    let Some(holder) = src else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    id == dt.source.0 && game.obj(id).zcc == dt.source.1
}

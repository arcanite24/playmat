//! Secret Invasion: "When this Aura enters, exile up to one target creature other than enchanted creature until this
//! Aura leaves the battlefield. Enchanted creature becomes a copy of that creature until this Aura leaves the
//! battlefield."

use super::*;

const ON_LEAVE_EFFECT: &str = "SecretInvasion.OnLeaveEffect";
const ON_LEAVE_CHECK: &str = "SecretInvasion.OnLeaveCheck";

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("SecretInvasion.SecretInvasionPredicate", other_than_enchanted),
    Handler::effect("SecretInvasion.SecretInvasionEffect", apply),
    Handler::effect(ON_LEAVE_EFFECT, on_leave_effect),
    Handler::trigger(ON_LEAVE_CHECK, "", on_leave_check),
];

fn other_than_enchanted(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let obj = game.obj(src);
    let attached = obj.attached_to.or(obj.lki_attached_to);
    attached.is_some_and(|(a, _)| a != id)
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    let Some((enchanted, ench_zcc)) = game.obj(src).attached_to else {
        return Some(());
    };
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone != Zone::Exile {
        return Some(());
    }
    game.obj_mut(target).exiled_with = Some((src, src_zcc));
    game.exiled_for_source.push((src, src_zcc, target));

    let copy_def = game.obj(target).copiable();
    {
        let o = game.obj_mut(enchanted);
        if o.printed_def.is_none() {
            o.printed_def = Some(o.def.clone());
        }
        o.copied_def = Some(copy_def.clone());
        o.def = copy_def;
    }

    let on_leave_eff: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": ON_LEAVE_EFFECT,
        "args": [
            src.0.to_string(),
            src_zcc.to_string(),
            enchanted.0.to_string(),
            ench_zcc.to_string(),
        ]
    }))
    .ok()?;
    let check: TriggerHandler = serde_json::from_value(serde_json::json!(ON_LEAVE_CHECK)).ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::LeavesAll { filter: Filter::default(), to_hand: false },
        effects: vec![on_leave_eff],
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
        check: Some(check),
        rule: "When {this} leaves the battlefield, return the exiled card to the battlefield under its owner's control."
            .into(),
    };
    create_delayed_trigger(game, cx.item, &ability, &[], (src, src_zcc), false, false, true);
    Some(())
}

fn on_leave_check(game: &Game, item: &StackItem) -> bool {
    let Some(holder) = item.from_delayed else { return false };
    if let Some(dt) = game.delayed_triggers.iter().find(|t| t.holder == holder) {
        return item.left == Some(dt.source.0) && game.obj(dt.source.0).zcc == dt.source.1 + 1;
    }
    game.resolving_item.as_ref().is_some_and(|r| r.from_delayed == Some(holder))
}

fn on_leave_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src_id = ObjId(cx.args.first()?.parse().ok()?);
    let src_zcc: u32 = cx.args.get(1)?.parse().ok()?;
    let ench_id = ObjId(cx.args.get(2)?.parse().ok()?);
    let ench_zcc: u32 = cx.args.get(3)?.parse().ok()?;

    return_from_exile_for_source(game, d, (src_id, src_zcc), "battlefield");

    if game.obj(ench_id).zone == Zone::Battlefield && game.obj(ench_id).zcc == ench_zcc {
        let o = game.obj_mut(ench_id);
        o.copied_def = None;
        if let Some(orig) = o.printed_def.take() {
            o.def = orig;
        }
    }
    Some(())
}

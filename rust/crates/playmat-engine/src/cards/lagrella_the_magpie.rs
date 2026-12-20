//! Lagrella, the Magpie: "When Lagrella, the Magpie enters, exile any number of other target creatures controlled by
//! different players until Lagrella leaves the battlefield. When an exiled card you control enters this way, put two
//! +1/+1 counters on it."

use super::*;
use crate::card::Filter;

const COUNTERS_EFFECT: &str = "LagrellaTheMagpie.LagrellaTheMagpieCountersEffect";
const ENTERED_TRIGGER: &str = "LagrellaTheMagpie.LagrellaTheMagpieTriggeredAbility";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("LagrellaTheMagpie.LagrellaTheMagpieEffect", apply),
    Handler::target(
        "LagrellaTheMagpie.LagrellaTheMagpieTarget",
        r#"new TargetPermanent(0, Integer.MAX_VALUE, new FilterCreaturePermanent("other creatures controlled by different players"), false)"#,
        can_target,
    ),
    Handler::trigger(
        "LagrellaTheMagpie.LagrellaTheMagpieTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(new AddCountersTargetEffect(CounterType.P1P1.createInstance(2)), StaticFilters.FILTER_PERMANENT)",
        entered_this_way,
    ),
    Handler::effect("LagrellaTheMagpie.LagrellaTheMagpieCountersEffect", put_two_counters),
];

/// `canTarget`: must be another permanent (`AnotherPredicate`) and share no controller with any creature already chosen.
fn can_target(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    if source == Some(id) {
        return false;
    }
    let controller = game.obj(id).controller;
    !game.chosen_before.iter().any(|t| match t {
        Target::Obj(o) => *o != id && game.obj(*o).zone == Zone::Battlefield && game.obj(*o).controller == controller,
        Target::Player(_) => false,
    })
}

/// Exiles the targeted creatures until Lagrella leaves the battlefield, and installs a delayed trigger that puts two
/// +1/+1 counters on any of those exiled cards that enters the battlefield under your control this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let targets: Vec<ObjId> = cx.objs(0).into_iter().filter(|o| game.obj(*o).zone == Zone::Battlefield).collect();
    if targets.is_empty() {
        return Some(());
    }
    let mut exiled = Vec::new();
    for o in targets {
        game.move_to(o, Zone::Exile);
        if game.obj(o).zone == Zone::Exile {
            game.exiled_until_leaves.push((src, zcc, o));
            exiled.push(Target::Obj(o));
        }
    }
    let counters_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": COUNTERS_EFFECT})).ok()?;
    let check_handler = serde_json::from_value(serde_json::json!(ENTERED_TRIGGER)).ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::EntersAll { filter: Filter::of(vec![]), include_self: false, graveyard: false, batch: false },
        effects: vec![counters_effect],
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
        check: Some(check_handler),
        rule: "When an exiled card you control enters this way, put two +1/+1 counters on it.".into(),
    };
    let delayed = EffectDef::CreateDelayedTriggerEffect {
        ability: Box::new(ability),
        end_of_turn: false,
        until_end_of_next_turn: false,
        until_your_next_turn: false,
        once: false,
        no_copy_targets: false,
    };
    cx.run_on(game, d, &[delayed], exiled);
    Some(())
}

/// Checks whether the entering permanent is controlled by this trigger's controller and matches one of the exiled cards
/// captured in `dt.targets` / `dt.target_zcc` (at `exiled_zcc + 1`).
fn entered_this_way(game: &Game, item: &StackItem) -> bool {
    let Some(h) = item.from_delayed else { return false };
    if game.resolving_item.as_ref().is_some_and(|r| r.from_delayed == Some(h)) {
        return true;
    }
    let Some(entering) = item.entering else { return false };
    let o = game.obj(entering);
    if o.zone != Zone::Battlefield || o.controller != item.controller {
        return false;
    }
    matches_exiled(game, h, entering)
}

fn matches_exiled(game: &Game, holder: ObjId, entering: ObjId) -> bool {
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else {
        return false;
    };
    let Some(ts) = dt.targets.first() else { return false };
    let Some(zccs) = dt.target_zcc.first() else { return false };
    let cur_zcc = game.obj(entering).zcc;
    ts.iter().zip(zccs.iter()).any(|(t, z)| *t == Target::Obj(entering) && cur_zcc == *z + 1)
}

/// Puts two +1/+1 counters on the entering permanent if it is still that same battlefield object.
fn put_two_counters(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(h) = cx.item.from_delayed else { return Some(()) };
    let Some(entering) = cx.item.entering else { return Some(()) };
    if game.obj(entering).zone == Zone::Battlefield && matches_exiled(game, h, entering) {
        add_counters_by(game, entering, "+1/+1", 2, Some(cx.controller()));
    }
    Some(())
}

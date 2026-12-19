//! Portcullis: "Whenever a creature enters, if there are two or more other creatures on the battlefield, exile that
//! creature. Return that card to the battlefield under its owner's control when Portcullis leaves the battlefield."

use super::*;

const DELAYED_CHECK: &str = "Portcullis.PortcullisReturnToBattlefieldTriggeredAbility";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Portcullis.PortcullisExileEffect", apply),
    Handler::trigger(DELAYED_CHECK, "", check_left),
];

/// Exiles the entering creature and creates a one-use delayed trigger returning that card to the battlefield under its
/// owner's control when Portcullis leaves the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    game.move_to(creature, Zone::Exile);
    if game.obj(creature).zone != Zone::Exile {
        return Some(());
    }
    game.exiled_for_source.push((cx.source.0, cx.source.1, creature));
    let check = serde_json::from_value::<TriggerHandler>(serde_json::json!(DELAYED_CHECK)).ok();
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::LeavesAll { filter: crate::card::Filter(Vec::new()), to_hand: false },
        effects: vec![EffectDef::ReturnToBattlefieldTargetEffect {
            your_control: false,
            tapped: false,
            counters: None,
        }],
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
        check,
        rule: "Return this card to the battlefield under its owner's control when {this} leaves the battlefield.".into(),
    };
    create_delayed_trigger(game, cx.item, &ability, &[vec![Target::Obj(creature)]], cx.source, false, false, true);
    Some(())
}

/// Fires only when the exact Portcullis permanent that exiled the creature leaves the battlefield.
fn check_left(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card)
    {
        return true;
    }
    let Some(h) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == h) else { return false };
    item.left == Some(dt.source.0)
        && (game.obj(dt.source.0).zcc == dt.source.1 || game.obj(dt.source.0).zcc == dt.source.1 + 1)
}

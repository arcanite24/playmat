//! Unstable Shapeshifter: "Whenever another creature enters, Unstable Shapeshifter becomes a copy of that creature,
//! except it has this ability."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UnstableShapeshifter.UnstableShapeshifterEffect", apply)];

/// Makes Unstable Shapeshifter become a copy of the entering creature (using LKI if it already left the battlefield),
/// keeping its own triggered copy ability.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(other) = cx.obj(0).or(cx.item.entering).or_else(|| {
        cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| {
            if let Target::Obj(o) = t {
                Some(*o)
            } else {
                None
            }
        })
    }) else {
        return Some(());
    };
    let mut copy = (*game.obj(other).copiable()).clone();
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": "UnstableShapeshifter.UnstableShapeshifterEffect"
    }))
    .expect("UnstableShapeshifter handler registered");
    let self_trigger = AbilityDef::TriggeredAbility {
        on: Trigger::EntersAll {
            filter: Filter(vec![Pred::Type { t: CardType::Creature }, Pred::Another]),
            include_self: false,
            graveyard: false,
            batch: false,
        },
        effects: vec![effect],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: true,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: None,
        rule: "Whenever another creature enters, {this} becomes a copy of that creature, except it has this ability."
            .into(),
    };
    copy.abilities.push(self_trigger);
    let src = cx.source_id();
    let copy = Arc::new(copy);
    let old = game.obj(src).def.clone();
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(old);
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}

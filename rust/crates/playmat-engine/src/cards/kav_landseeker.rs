//! Kav Landseeker: "Menace. When this creature enters, create a Lander token. At the beginning of the end step on
//! your next turn, sacrifice that token."

use super::*;

const SAC_HANDLER: &str = "KavLandseeker.KavLandseekerSacrificeEffect";
const CHECK_HANDLER: &str = "KavLandseeker.KavLandseekerDelayedTrigger";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KavLandseeker.KavLandseekerEffect", apply).tokens(&["LanderToken"]),
    Handler::effect("KavLandseeker.KavLandseekerSacrificeEffect", sac_token),
    Handler::trigger(
        "KavLandseeker.KavLandseekerDelayedTrigger",
        "new BeginningOfEndStepTriggeredAbility(TargetController.YOU, new SacrificeTargetEffect(), false)",
        is_next_turn,
    ),
];

/// Creates a Lander token and schedules a delayed trigger to sacrifice it at the beginning of the end step on your
/// next turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let you = cx.controller();
    let before: Vec<ObjId> = game.battlefield.iter().copied().collect();
    cx.create_tokens(game, d, token, 1);
    if d.stopped() {
        return None;
    }
    let made: Vec<Target> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !before.contains(id) && game.obj(*id).token && game.obj(*id).controller == you)
        .map(Target::Obj)
        .collect();
    let created_turn = game.turn;
    let sac_effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": SAC_HANDLER,
        "args": [created_turn.to_string()],
    }))
    .ok()?;
    let check: TriggerHandler = serde_json::from_value(serde_json::json!(CHECK_HANDLER)).ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::StepBegins {
            step: "end".into(),
            who: "you".into(),
            graveyard: false,
            suspended: false,
            command: true,
        },
        effects: vec![sac_effect],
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
        rule: "At the beginning of the end step on your next turn, sacrifice that token.".into(),
    };
    create_delayed_trigger(game, cx.item, &ability, &[made], cx.source, false, true, true);
    Some(())
}

/// Ensures the delayed end-step trigger fires on the controller's next turn rather than the turn it was created.
fn is_next_turn(game: &Game, item: &StackItem) -> bool {
    let Some(EffectDef::CardEffect { args, .. }) = item
        .ability
        .and_then(|(i, _)| game.item_def(item).abilities.get(i))
        .and_then(|a| match a {
            AbilityDef::TriggeredAbility { effects, .. } => effects.first(),
            _ => None,
        })
    else {
        return false;
    };
    let Some(created_turn) = args.first().and_then(|s| s.parse::<u32>().ok()) else {
        return false;
    };
    game.turn > created_turn
}

/// Sacrifices the tracked Lander token(s) if still on the battlefield as the same object(s).
fn sac_token(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(targets) = cx.item.targets.first() else { return Some(()) };
    let Some(zccs) = cx.item.target_zcc.first() else { return Some(()) };
    for (t, zcc) in targets.iter().zip(zccs.iter()) {
        if let Target::Obj(id) = *t {
            if game.obj(id).zone == Zone::Battlefield && game.obj(id).zcc == *zcc {
                sacrifice(game, id);
            }
        }
    }
    Some(())
}

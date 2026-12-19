//! Dance of Many: "When Dance of Many enters, create a token that's a copy of target nontoken creature.
//! When Dance of Many leaves the battlefield, exile the token. When the token leaves the battlefield, sacrifice
//! Dance of Many. At the beginning of your upkeep, sacrifice Dance of Many unless you pay {U}{U}."

use super::*;

const TOKEN_LEAVES_HANDLER: &str = "DanceOfMany.TokenLeavesAbility";
const SACRIFICE_DANCE_HANDLER: &str = "DanceOfMany.SacrificeDanceEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("DanceOfMany.DanceOfManyCreateTokenCopyEffect", create_token_copy),
    Handler::effect("DanceOfMany.DanceOfManyExileTokenEffect", exile_token),
    Handler::effect(SACRIFICE_DANCE_HANDLER, sacrifice_dance),
    Handler::continuous(TOKEN_LEAVES_HANDLER, token_affects, Layer::Ability(grant_token_leaves)).lasting(),
];

/// Creates a token copy of the targeted nontoken creature, marks it as belonging to this Dance of Many, and
/// grants it a lasting trigger to sacrifice this Dance of Many when the token leaves the battlefield.
fn create_token_copy(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield || !cx.source_on_battlefield(game) {
        return Some(());
    }
    let (src, src_zcc) = cx.source;
    let made = token_copy_with(game, d, target, you, None, false);
    if d.stopped() {
        return None;
    }
    let mark = format!("dance_of_many:{}:{}", src.0, src_zcc);
    let static_eff: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardStatic",
        "handler": TOKEN_LEAVES_HANDLER,
        "args": [src.0.to_string(), src_zcc.to_string()],
    }))
    .ok()?;
    for t in made {
        if game.obj(t).zone == Zone::Battlefield {
            game.obj_mut(t).marks.push(mark.clone());
            resolve_static(game, d, &static_eff, src, you, &[vec![Target::Obj(t)]])?;
        }
    }
    Some(())
}

/// Exiles the token(s) created by this instance of Dance of Many when it leaves the battlefield.
fn exile_token(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mark = format!("dance_of_many:{}:{}", cx.source.0.0, cx.source.1);
    let tokens: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).marks.iter().any(|m| m == &mark))
        .collect();
    for t in tokens {
        if game.obj(t).zone == Zone::Battlefield {
            game.move_to(t, Zone::Exile);
        }
    }
    Some(())
}

/// Sacrifices the linked Dance of Many if it is still that same permanent on the battlefield.
fn sacrifice_dance(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(id_num) = cx.args.first().and_then(|s| s.parse::<u32>().ok()) else {
        return Some(());
    };
    let Some(zcc) = cx.args.get(1).and_then(|s| s.parse::<u32>().ok()) else {
        return Some(());
    };
    let dance = ObjId(id_num);
    if game.obj(dance).zone == Zone::Battlefield && game.obj(dance).zcc == zcc {
        sacrifice(game, dance);
    }
    Some(())
}

/// Applies only to the created token while it remains on the battlefield.
fn token_affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Grants "When this permanent leaves the battlefield, sacrifice Dance of Many."
fn grant_token_leaves(_game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let (Some(src_id), Some(src_zcc)) = (cx.args.first(), cx.args.get(1)) else {
        return Vec::new();
    };
    let Some(sac_effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardEffect",
        "handler": SACRIFICE_DANCE_HANDLER,
        "args": [src_id, src_zcc],
    }))
    .ok() else {
        return Vec::new();
    };
    vec![AbilityDef::TriggeredAbility {
        on: Trigger::LeavesBattlefield,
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
        check: None,
        rule: "When this permanent leaves the battlefield, sacrifice Dance of Many.".into(),
    }]
}

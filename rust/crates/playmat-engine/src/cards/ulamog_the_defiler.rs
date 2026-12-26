//! Ulamog, the Defiler: "When you cast this spell, target opponent exiles half their library, rounded up."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("UlamogTheDefiler.UlamogTheDefilerTargetEffect", apply),
    Handler::value("UlamogTheDefiler.UlamogTheDefilerValue", max_exile_mv),
    Handler::continuous("UlamogTheDefiler.UlamogTheDefilerContinuousAbility", is_source, Layer::Ability(annihilator)),
];

/// Exiles the top half (rounded up) of the target opponent's library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let to_exile = game.player(opp).library.len().div_ceil(2);
    let cards: Vec<ObjId> = game.player(opp).library.iter().take(to_exile).copied().collect();
    for c in cards {
        game.move_to(c, Zone::Exile);
    }
    Some(())
}

fn max_exile_mv(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.exile.iter().map(|&id| game.obj(id).def.mana_value() as i32).max().unwrap_or(0)
}

fn is_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield
}

fn annihilator(game: &Game, _cx: &StaticCx, id: ObjId) -> Vec<AbilityDef> {
    let k = game.obj(id).counter("+1/+1").max(0);
    // Matches `AnnihilatorAbility.java` + `CardUtil.numberToText(int)` (0..=20 spelled out).
    let words = match k {
        0 => "zero permanents".to_string(),
        1 => "a permanent".to_string(),
        2 => "two permanents".to_string(),
        3 => "three permanents".to_string(),
        4 => "four permanents".to_string(),
        5 => "five permanents".to_string(),
        6 => "six permanents".to_string(),
        7 => "seven permanents".to_string(),
        8 => "eight permanents".to_string(),
        9 => "nine permanents".to_string(),
        10 => "ten permanents".to_string(),
        11 => "eleven permanents".to_string(),
        12 => "twelve permanents".to_string(),
        13 => "thirteen permanents".to_string(),
        14 => "fourteen permanents".to_string(),
        15 => "fifteen permanents".to_string(),
        16 => "sixteen permanents".to_string(),
        17 => "seventeen permanents".to_string(),
        18 => "eighteen permanents".to_string(),
        19 => "nineteen permanents".to_string(),
        20 => "twenty permanents".to_string(),
        _ => format!("{k} permanents"),
    };
    let rule = format!("Annihilator {k} <i>(Whenever this creature attacks, defending player sacrifices {words}.)</i>");
    let Ok(ab) = serde_json::from_value::<AbilityDef>(serde_json::json!({
        "class": "TriggeredAbility",
        "java": "AnnihilatorAbility",
        "optional": false,
        "on": {"e": "attacks"},
        "set_target_pointer_player": true,
        "effects": [{"class": "SacrificeEffect", "filter": [], "amount": k}],
        "rule": rule
    })) else {
        return Vec::new();
    };
    vec![ab]
}

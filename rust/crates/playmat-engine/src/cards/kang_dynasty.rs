//! Kang Dynasty: "I, II: For each opponent, tap up to one target creature that player controls. Goad those
//! creatures. Until your next turn, whenever any of those creatures deals combat damage to a player, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KangDynasty.KangDynastyEffect", apply),
    Handler::predicate("KangDynasty.KangDynastyCreature", is_watched_creature),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = cx
        .legal
        .iter()
        .flat_map(|g| g.iter())
        .filter_map(|t| if let Target::Obj(o) = t { Some(*o) } else { None })
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let rule = "Until your next turn, whenever any of those creatures deals combat damage to a player, draw a card.";
    let Ok(ability) = serde_json::from_value::<AbilityDef>(serde_json::json!({
        "class": "TriggeredAbility",
        "on": {
            "e": "combat_damage_to_player_all",
            "filter": [{"p": "card", "handler": "KangDynasty.KangDynastyCreature"}],
        },
        "effects": [{"class": "DrawCardSourceControllerEffect", "amount": 1}],
        "rule": rule,
    })) else {
        return Some(());
    };
    let mut def = (*game.obj(cx.source_id()).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    let target_objs: Vec<Target> = creatures.iter().copied().map(Target::Obj).collect();
    let target_zccs: Vec<u32> = creatures.iter().map(|&o| game.obj(o).zcc).collect();
    game.delayed_triggers.push(crate::state::DelayedTrigger {
        holder,
        source: cx.source,
        targets: vec![target_objs],
        target_zcc: vec![target_zccs],
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: Some(you),
        once: false,
    });
    Some(())
}

fn is_watched_creature(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(holder) = source else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|dt| dt.holder == holder) else {
        return false;
    };
    let zcc = game.obj(id).zcc;
    dt.targets.first().zip(dt.target_zcc.first()).is_some_and(|(ts, zs)| {
        ts.iter().zip(zs.iter()).any(|(t, z)| *t == Target::Obj(id) && *z == zcc)
    })
}

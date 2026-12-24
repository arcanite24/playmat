//! Shelob, Child of Ungoliant: "Deathtouch, ward {2}. Other Spiders you control have deathtouch and ward {2}.
//! Whenever another creature dealt damage this turn by a Spider you controlled dies, create a token that's a copy of
//! that creature, except it's a Food artifact with \"{2}, {T}, Sacrifice this artifact: You gain 3 life,\" and it loses
//! all other card types."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "ShelobChildOfUngoliant.ShelobChildOfUngoliantTriggeredAbility",
        "new DiesCreatureTriggeredAbility($0, false, StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURE, true)",
        damaged_by_spider,
    ),
    Handler::effect("ShelobChildOfUngoliant.ShelobChildOfUngoliantEffect", make_food_copy),
];

/// Checks whether the dying creature was dealt damage this turn by a Spider controlled by this ability's controller.
fn damaged_by_spider(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some((died, _)) = t.died else { return false };
    if died == t.card {
        return false;
    }
    let died_zcc = game.obj(died).zcc;
    let you = t.controller;
    game.watch.damage.iter().any(|d| {
        if d.source_controller != you || d.to != Target::Obj(died) || d.to_zcc + 1 != died_zcc {
            return false;
        }
        let src_obj = game.obj(d.source);
        if src_obj.zone == Zone::Battlefield && src_obj.zcc == d.source_zcc {
            game.has_subtype(d.source, "Spider")
        } else {
            src_obj
                .lki_def
                .as_ref()
                .map_or_else(|| src_obj.def.subtypes.iter().any(|s| s == "Spider"), |ld| ld.subtypes.iter().any(|s| s == "Spider"))
        }
    })
}

fn is_artifact_subtype(s: &str) -> bool {
    matches!(
        s,
        "Attraction"
            | "Blood"
            | "Bobblehead"
            | "Clue"
            | "Contraption"
            | "Equipment"
            | "Food"
            | "Fortification"
            | "Gold"
            | "Incubator"
            | "Junk"
            | "Map"
            | "Powerstone"
            | "Role"
            | "Spacecraft"
            | "Treasure"
            | "Vehicle"
    )
}

/// Creates a Food artifact token copy of the creature that died, removing all other card types and non-artifact subtypes.
fn make_food_copy(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(died) = cx.obj(0).or_else(|| cx.item.died.map(|(id, _)| id)) else {
        return Some(());
    };
    let food_ability: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "SimpleActivatedAbility",
        "effects": [{"class": "GainLifeEffect", "amount": 3}],
        "cost": [
            {"class": "ManaCost", "cost": "{2}"},
            {"class": "TapSourceCost"},
            {"class": "SacrificeSourceCost"}
        ],
        "rule": "{2}, {T}, Sacrifice {this}: You gain 3 life."
    }))
    .expect("valid FoodAbility json");

    let mods = |def: &mut CardDef| {
        def.types = vec![CardType::Artifact];
        def.subtypes.retain(|s| is_artifact_subtype(s));
        if !def.subtypes.iter().any(|s| s == "Food") {
            def.subtypes.push("Food".into());
        }
        def.abilities.push(food_ability.clone());
    };
    token_copy_modified(game, d, died, you, 1, &mods);
    if d.stopped() {
        return None;
    }
    Some(())
}

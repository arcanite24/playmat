//! Animal Friend: "Enchant creature.
//! Enchanted creature has \"Whenever this creature attacks, create a 1/1 green Squirrel creature token. Put a +1/+1
//! counter on that token for each Aura and Equipment attached to this creature other than Animal Friend.\""

use super::*;
use crate::card::TokenDef;

const TOKEN_EFFECT_HANDLER: &str = "AnimalFriend.AnimalFriendTokenEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("AnimalFriend.AnimalFriendEffect", affects, Layer::Ability(grant_ability)),
    Handler::effect(TOKEN_EFFECT_HANDLER, create_squirrel),
];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let src = game.obj(cx.source);
    src.zone == Zone::Battlefield
        && src.attached_to.is_some_and(|(to, zcc)| to == id && zcc == game.obj(id).zcc)
}

fn grant_ability(_game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let rule = "Whenever this creature attacks, create a 1/1 green Squirrel creature token. Put a +1/+1 counter on \
                that token for each Aura and Equipment attached to this creature other than Animal Friend.";
    let Ok(ability) = serde_json::from_value::<AbilityDef>(serde_json::json!({
        "class": "TriggeredAbility",
        "on": {"e": "attacks"},
        "effects": [{
            "class": "CardEffect",
            "handler": TOKEN_EFFECT_HANDLER,
            "args": [cx.source.0.to_string()],
        }],
        "rule": rule,
    })) else {
        return Vec::new();
    };
    vec![ability]
}

fn create_squirrel(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creature = cx.source_id();
    let aura_id: Option<u32> = cx.args.first().and_then(|s| s.parse().ok());
    let token = TokenDef {
        name: "Squirrel".into(),
        class: "SquirrelToken".into(),
        types: vec![CardType::Creature],
        colors: vec![Color::G],
        subtypes: vec!["Squirrel".into()],
        supertypes: Vec::new(),
        power: 1,
        toughness: 1,
        abilities: Vec::new(),
        all_creature_types: false,
        loyalty: None,
        images: std::collections::BTreeMap::new(),
        back: None,
        cost: String::new(),
    };
    let def = Arc::new(token.card());
    let id = game.create_obj(def, you, Zone::Library);
    let o = game.obj_mut(id);
    o.token = true;
    o.trigger_order = (1 << 32) + id.0 as u64;
    enter_battlefield(game, d, id, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(creature).zone == Zone::Battlefield {
        let creature_zcc = game.obj(creature).zcc;
        let count = game
            .battlefield
            .iter()
            .filter(|&&att| {
                if aura_id == Some(att.0) {
                    return false;
                }
                let o = game.obj(att);
                o.attached_to == Some((creature, creature_zcc))
                    && (game.has_subtype(att, "Aura") || game.has_subtype(att, "Equipment"))
            })
            .count() as i32;
        if count > 0 && game.obj(id).zone == Zone::Battlefield {
            put_counters(game, id, "+1/+1", count, you);
        }
    }
    Some(())
}

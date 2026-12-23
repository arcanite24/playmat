//! Weeping Angel:
//! - "Whenever an opponent casts a creature spell, Weeping Angel isn't a creature until end of turn."
//!   (`WeepingAngelMarbleizeEffect`)
//! - "If Weeping Angel would deal combat damage to a creature, prevent that damage and that creature's owner
//!   shuffles it into their library." (`WeepingAngelDamageEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "WeepingAngel.WeepingAngelMarbleizeEffect",
        affects_self,
        Layer::SetCardTypes(remove_creature_type),
    )
    .and_layers(&[Layer::SetSubTypes(remove_creature_subtypes)]),
    Handler::replacement(
        "WeepingAngel.WeepingAngelDamageEffect",
        &[EventType::DamagePermanent],
        applies_combat_damage_to_creature,
        prevent_and_shuffle,
    ),
];

fn affects_self(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield
}

fn remove_creature_type(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<CardType>> {
    let mut types = game.obj(id).def.types.clone();
    types.retain(|&t| t != CardType::Creature);
    Some(types)
}

fn remove_creature_subtypes(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let def = &game.obj(id).def;
    if def.types.contains(&CardType::Kindred) {
        return None;
    }
    let kept: Vec<String> = def
        .subtypes
        .iter()
        .filter(|s| {
            matches!(
                s.as_str(),
                "Equipment"
                    | "Vehicle"
                    | "Fortification"
                    | "Clue"
                    | "Food"
                    | "Treasure"
                    | "Blood"
                    | "Gold"
                    | "Powerstone"
                    | "Map"
                    | "Bobblehead"
                    | "Attraction"
                    | "Contraption"
                    | "Spacecraft"
            )
        })
        .cloned()
        .collect();
    Some(kept)
}

fn applies_combat_damage_to_creature(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::DamagePermanent || !ev.combat || !ev.preventable || ev.source != Some(cx.source) {
        return false;
    }
    ev.target.is_some_and(|t| game.obj(t).zone == Zone::Battlefield && game.has_type(t, CardType::Creature))
}

fn prevent_and_shuffle(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    if let Some(target) = ev.target {
        if game.obj(target).zone == Zone::Battlefield {
            let owner = game.obj(target).owner;
            game.move_to(target, Zone::Library);
            let mut lib = std::mem::take(&mut game.player_mut(owner).library);
            game.rng.shuffle(&mut lib);
            game.player_mut(owner).library = lib;
        }
    }
    false
}

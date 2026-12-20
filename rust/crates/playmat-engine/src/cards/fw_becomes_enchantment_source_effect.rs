//! `BecomesEnchantmentSourceEffect`: the source permanent becomes an enchantment and loses all other card types
//! and non-enchantment subtypes (Opal Acrolith).

use super::*;

/// Enchantment subtypes (`SubTypeSet.EnchantmentType` in `SubType.java`).
const ENCHANTMENT_TYPES: &[&str] = &[
    "Aura",
    "Background",
    "Cartouche",
    "Case",
    "Class",
    "Curse",
    "Plan",
    "Role",
    "Room",
    "Rune",
    "Saga",
    "Shard",
    "Shrine",
];

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "BecomesEnchantmentSourceEffect",
    affects,
    Layer::SetCardTypes(set_types),
)
.and_layers(&[Layer::SetSubTypes(set_subtypes)])
.on_start(start)
.lasting()];

/// Locks in the source permanent and its zone-change count (`affectedObjectList` in Java `init`).
fn start(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let o = game.obj(cx.source);
    if o.zone != Zone::Battlefield {
        return Some(Vec::new());
    }
    Some(vec![(Target::Obj(cx.source), o.zcc)])
}

/// Applies only while the locked-in permanent remains on the battlefield.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Replaces all card types with Enchantment only.
fn set_types(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Enchantment])
}

/// Retains only enchantment subtypes (`retainAllEnchantmentSubTypes`).
fn set_subtypes(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    Some(
        game.obj(id)
            .def
            .subtypes
            .iter()
            .filter(|s| ENCHANTMENT_TYPES.contains(&s.as_str()))
            .cloned()
            .collect(),
    )
}

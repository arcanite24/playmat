//! One with the Stars: "Enchant creature or enchantment. Enchanted permanent is an enchantment and loses all other
//! card types."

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
    "OneWithTheStars.OneWithTheStarsEffect",
    is_attached,
    Layer::SetCardTypes(set_types),
)
.and_layers(&[Layer::SetSubTypes(set_subtypes)])];

/// Matches the permanent this Aura is currently attached to.
fn is_attached(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.attached(cx.source) == Some(id)
}

/// Replaces all card types with Enchantment only.
fn set_types(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Enchantment])
}

/// Retains only enchantment subtypes (`retainAllEnchantmentSubTypes` and `setIsAllCreatureTypes(false)`).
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

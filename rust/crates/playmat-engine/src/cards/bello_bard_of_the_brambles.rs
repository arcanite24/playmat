//! Bello, Bard of the Brambles: "During your turn, each non-Equipment artifact and non-Aura enchantment you control
//! with mana value 4 or greater is a 4/4 Elemental creature in addition to its other types and has indestructible,
//! haste, and \"Whenever this creature deals combat damage to a player, draw a card.\""

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "BelloBardOfTheBrambles.BelloBardOfTheBramblesEffect",
    is_affected,
    Layer::CardType(add_creature),
)
.abilities(&[
    "IndestructibleAbility.getInstance()",
    "HasteAbility.getInstance()",
    "new DealsCombatDamageToAPlayerTriggeredAbility(new DrawCardSourceControllerEffect(1))",
])
.and_layers(&[Layer::Type(add_elemental), Layer::Ability(granted_abilities), Layer::SetPt(set_pt)])];

/// Matches non-Equipment artifacts and non-Aura enchantments you control with mana value 4 or greater during your turn.
fn is_affected(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if game.active != Some(cx.controller) || game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let o = game.obj(id);
    if o.zone != Zone::Battlefield || o.phased_out || o.controller != cx.controller {
        return false;
    }
    let is_art_or_ench = game.has_type(id, CardType::Artifact) || game.has_type(id, CardType::Enchantment);
    is_art_or_ench
        && !game.has_subtype(id, "Equipment")
        && !game.has_subtype(id, "Aura")
        && o.def.mana_value() >= 4
}

/// Adds the Creature card type in Layer 4.
fn add_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

/// Adds the Elemental subtype in Layer 4.
fn add_elemental(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Elemental".into()]
}

/// Grants indestructible, haste, and the combat-damage draw trigger in Layer 6.
fn granted_abilities(_: &Game, cx: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    cx.abilities
        .iter()
        .cloned()
        .map(|mut a| {
            if let AbilityDef::TriggeredAbility { ref mut rule, .. } = a {
                if rule.is_empty() {
                    *rule = "Whenever {this} deals combat damage to a player, draw a card.".into();
                }
            }
            a
        })
        .collect()
}

/// Sets base power and toughness to 4/4 in Layer 7b.
fn set_pt(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (4, 4)
}

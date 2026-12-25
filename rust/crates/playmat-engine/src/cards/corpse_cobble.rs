//! Corpse Cobble: "As an additional cost to cast this spell, sacrifice any number of creatures. Create an X/X blue
//! and black Zombie creature token with menace, where X is the total power of the sacrificed creatures."

use super::*;
use crate::card::{Color, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("CorpseCobble.CorpseCobbleEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x_value = cx.item.sacrificed_stats[0];
    let token = TokenDef {
        name: "Zombie Token".into(),
        class: "ZombieMenaceToken".into(),
        types: vec![CardType::Creature],
        colors: vec![Color::U, Color::B],
        subtypes: vec!["Zombie".into()],
        supertypes: Vec::new(),
        power: x_value,
        toughness: x_value,
        abilities: vec![AbilityDef::MenaceAbility],
        all_creature_types: false,
        loyalty: None,
        images: std::collections::BTreeMap::new(),
        back: None,
        cost: String::new(),
    };
    cx.create_tokens(game, d, &token, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}

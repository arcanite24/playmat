//! Zur, Eternal Schemer: "Flying. Enchantment creatures you control have deathtouch, lifelink, and hexproof.
//! {1}{W}: Target non-Aura enchantment you control becomes a creature in addition to its other types and has base
//! power and toughness each equal to its mana value."

use super::*;
use crate::card::{Duration, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("ZurEternalSchemer.ZurEternalSchemerEffect", apply)];

/// Makes the target non-Aura enchantment a creature in addition to its other types with base power and toughness each
/// equal to its mana value, for as long as it remains on the battlefield (`Duration.EndOfGame`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let mv = game.obj(target).def.mana_value() as i32;
    let token = TokenDef {
        name: String::new(),
        class: String::new(),
        types: vec![CardType::Creature],
        colors: Vec::new(),
        subtypes: Vec::new(),
        supertypes: Vec::new(),
        power: mv,
        toughness: mv,
        abilities: Vec::new(),
        all_creature_types: false,
        loyalty: None,
        images: Default::default(),
        back: None,
        cost: String::new(),
    };
    // `Duration::WhileOnBattlefield` takes the non-EoT, non-UntilYourNextTurn branch in `BecomesCreatureTargetEffect`,
    // saving `printed_def` so the change lasts until the target leaves the battlefield.
    // `still_land: true` keeps all prior card types and creature subtypes intact.
    let e = EffectDef::BecomesCreatureTargetEffect {
        token,
        duration: Duration::WhileOnBattlefield,
        lose_abilities: false,
        still_land: true,
        named: None,
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(target)]);
    Some(())
}

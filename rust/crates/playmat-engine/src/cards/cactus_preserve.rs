//! Cactus Preserve: "Cactus Preserve enters tapped. {T}: Add one mana of any type that a land you control could
//! produce. {3}: Until end of turn, Cactus Preserve becomes an X/X green Plant creature with reach, where X is the
//! greatest mana value among your commanders. It's still a land."

use super::*;
use crate::card::{AbilityDef, Duration, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("CactusPreserve.CactusPreserveEffect", apply)];

/// Turns Cactus Preserve into an X/X green Plant creature with reach until end of turn, still a land, where X is
/// the greatest mana value among your commanders.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = game
        .player(you)
        .commanders
        .iter()
        .map(|&c| game.obj(c).def.mana_value() as i32)
        .max()
        .unwrap_or(0);
    let token = TokenDef {
        types: vec![CardType::Creature],
        colors: vec![Color::G],
        subtypes: vec!["Plant".into()],
        power: x,
        toughness: x,
        abilities: vec![AbilityDef::ReachAbility],
        ..Default::default()
    };
    let e = EffectDef::BecomesCreatureSourceEffect {
        token,
        retain: true,
        duration: Duration::EndOfTurn,
    };
    cx.run(game, d, &[e]);
    if d.stopped() {
        return None;
    }
    Some(())
}

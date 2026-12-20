//! Vastwood Animist: "{T}: Target land you control becomes an X/X Elemental creature until end of turn, where X is the
//! number of Allies you control. It's still a land."

use super::*;
use crate::card::{Duration, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("VastwoodAnimist.VastwoodAnimistEffect", apply)];

/// Turns the target land into an X/X Elemental creature until end of turn, still a land, where X is the number of
/// Allies the controller controls.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = game
        .battlefield
        .iter()
        .filter(|&&o| !game.obj(o).phased_out && game.obj(o).controller == you && game.has_subtype(o, "Ally"))
        .count() as i32;
    let token = TokenDef {
        types: vec![CardType::Creature],
        subtypes: vec!["Elemental".into()],
        power: amount,
        toughness: amount,
        ..Default::default()
    };
    let e = EffectDef::BecomesCreatureTargetEffect {
        token,
        duration: Duration::EndOfTurn,
        lose_abilities: false,
        still_land: true,
        named: None,
    };
    cx.run(game, d, &[e]);
    if d.stopped() {
        return None;
    }
    Some(())
}

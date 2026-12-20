//! Spoils of Blood: "Create an X/X black Horror creature token, where X is the number of creatures that died this
//! turn."

use super::*;
use crate::card::TokenDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpoilsOfBlood.SpoilsOfBloodEffect", apply)];

/// Creates an X/X black Horror creature token, where X is the number of creatures that died this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = game.creatures_died as i32;
    let token = TokenDef {
        name: "Horror Token".into(),
        class: "HorrorXXBlackToken".into(),
        types: vec![CardType::Creature],
        colors: vec![Color::B],
        subtypes: vec!["Horror".into()],
        power: x,
        toughness: x,
        ..TokenDef::default()
    };
    cx.create_tokens(game, d, &token, 1);
    (!d.stopped()).then_some(())
}

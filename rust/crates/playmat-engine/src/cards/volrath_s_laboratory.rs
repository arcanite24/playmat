//! Volrath's Laboratory: "As Volrath's Laboratory enters, choose a color and a creature type. {5}, {T}: Create a 2/2
//! creature token of the chosen color and type."

use super::*;
use crate::card::TokenDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("VolrathsLaboratory.VolrathsLaboratoryEffect", apply)];

/// Creates a 2/2 creature token of the color and creature type chosen as Volrath's Laboratory entered.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let Some(color) = super::hall_of_triumph::chosen_color(game, src) else {
        return Some(());
    };
    let Some(sub_type) = game.obj(src).chosen_type.clone() else {
        return Some(());
    };
    let token = TokenDef {
        name: format!("{sub_type} Token"),
        class: "VolrathsLaboratoryToken".into(),
        types: vec![CardType::Creature],
        colors: vec![color],
        subtypes: vec![sub_type],
        power: 2,
        toughness: 2,
        ..TokenDef::default()
    };
    cx.create_tokens(game, d, &token, 1);
    (!d.stopped()).then_some(())
}

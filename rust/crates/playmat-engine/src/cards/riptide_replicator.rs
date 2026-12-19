//! Riptide Replicator: "As Riptide Replicator enters, choose a color and a creature type. Riptide Replicator enters
//! with X charge counters on it. {4}, {T}: Create an X/X creature token of the chosen color and type, where X is the
//! number of charge counters on Riptide Replicator."

use super::*;
use crate::card::TokenDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("RiptideReplicator.RiptideReplicatorEffect", apply)];

/// Creates an X/X creature token of the chosen color and creature type, where X is the number of charge counters on
/// the source permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let Some(color) = super::hall_of_triumph::chosen_color(game, src) else {
        return Some(());
    };
    let Some(sub_type) = game.obj(src).chosen_type.clone() else {
        return Some(());
    };
    let x = game.obj(src).counter("charge");
    let token = TokenDef {
        name: format!("{sub_type} Token"),
        class: "RiptideReplicatorToken".into(),
        types: vec![CardType::Creature],
        colors: vec![color],
        subtypes: vec![sub_type],
        power: x,
        toughness: x,
        ..TokenDef::default()
    };
    cx.create_tokens(game, d, &token, 1);
    (!d.stopped()).then_some(())
}

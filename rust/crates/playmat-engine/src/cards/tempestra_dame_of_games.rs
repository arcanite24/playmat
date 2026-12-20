//! Tempestra, Dame of Games: "{2}{R}, {T}, Sacrifice an artifact: Create a token that's a copy of another target
//! creature you control, except it isn't legendary. It gains haste. Sacrifice it at the beginning of the next end
//! step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TempestraDameOfGames.TempestraDameOfGamesEffect", apply)];

/// Creates a nonlegendary token copy of the targeted creature with haste, then schedules a delayed trigger to
/// sacrifice it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(of) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(of).zone != Zone::Battlefield {
        return Some(());
    }
    let first = game.objs.len();
    let e = EffectDef::CreateTokenCopyTargetEffect {
        number: None,
        becomes_artifact: false,
        not_legendary: true,
        add_types: Vec::new(),
        haste: true,
        flying: false,
        power: None,
        toughness: None,
        only_subtype: None,
        add_subtypes: Vec::new(),
        only_color: Vec::new(),
        abilities: Vec::new(),
        legendary: false,
        tapped: false,
        attacking: false,
    };
    cx.run(game, d, &[e]);
    if d.stopped() {
        return None;
    }
    let made: Vec<ObjId> = (first..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|&o| game.obj(o).token && game.obj(o).zone == Zone::Battlefield)
        .collect();
    remove_tokens_at_next_end_step(game, &made, cx.source_id(), cx.controller(), false);
    Some(())
}

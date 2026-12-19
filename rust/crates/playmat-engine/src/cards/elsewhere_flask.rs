//! Elsewhere Flask: "Sacrifice Elsewhere Flask: Choose a basic land type. Each land you control becomes that type
//! until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElsewhereFlask.ElsewhereFlaskEffect", apply)];

/// Prompts for a basic land type and turns each land the controller currently controls into that type until end of
/// turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> =
        ["Forest", "Island", "Mountain", "Plains", "Swamp"].iter().map(|c| c.to_string()).collect();
    let q = Query::Choice { message: "Choose a basic land type".into(), choices: choices.clone() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.obj(id).controller == you && game.has_type(id, CardType::Land))
        .collect();
    for land in lands {
        let land_zcc = game.obj(land).zcc;
        game.land_becomes.push(crate::state::LandBecomes {
            land,
            land_zcc,
            source: None,
            until_eot: true,
            lose_other: true,
            land_types: vec![chosen.clone()],
        });
    }
    refresh_land_types(game);
    Some(())
}

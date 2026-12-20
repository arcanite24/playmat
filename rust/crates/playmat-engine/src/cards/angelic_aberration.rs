//! Angelic Aberration: "When this creature enters, sacrifice any number of creatures each with base power or
//! toughness 1 or less. Create that many 4/4 colorless Eldrazi Angel creature tokens with flying and vigilance."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("AngelicAberration.AngelicAberrationEffect", apply).tokens(&["EldraziAngelToken"])];

/// sacrifices any number of controlled creatures with base power or toughness 1 or less, then makes that many tokens
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_type(id, CardType::Creature) && {
                let (bp, bt) = game.base_power_toughness(id);
                bp <= 1 || bt <= 1
            }
        })
        .collect();
    let chosen = choose_cards_rounds_rule(
        game,
        d,
        you,
        &possible,
        0,
        usize::MAX,
        "sacrifice creatures with base power or toughness 1 or less",
    )?;
    let mut sacrificed = 0;
    for p in chosen {
        if game.obj(p).zone == Zone::Battlefield && !game.obj(p).phased_out {
            let zcc = game.obj(p).zcc;
            sacrifice(game, p);
            if game.obj(p).zone != Zone::Battlefield || game.obj(p).zcc != zcc {
                sacrificed += 1;
            }
        }
    }
    if sacrificed > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], sacrificed);
    }
    Some(())
}

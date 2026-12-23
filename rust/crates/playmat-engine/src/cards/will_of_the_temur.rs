//! Will of the Temur: "Create a token that's a copy of target permanent, except it's a 4/4 Dragon creature with flying
//! in addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WillOfTheTemur.WillOfTheTemurEffect", apply),
    Handler::value("WillOfTheTemur.WillOfTheTemurValue", max_perm_mv),
];

/// Creates a token copy of the targeted permanent modified to also be a 4/4 Dragon creature with flying.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    token_copy_modified(game, d, perm, cx.controller(), 1, &|def| {
        if !def.types.contains(&CardType::Creature) {
            def.types.push(CardType::Creature);
        }
        if !def.subtypes.iter().any(|s| s == "Dragon") {
            def.subtypes.push("Dragon".into());
        }
        def.remove_pt_cda();
        def.power = 4;
        def.toughness = 4;
        def.abilities.push(AbilityDef::FlyingAbility);
    });
    (!d.stopped()).then_some(())
}

fn max_perm_mv(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == you)
        .map(|&id| game.obj(id).def.mana_value() as i32)
        .max()
        .unwrap_or(0)
}

//! Marisi, Breaker of the Coil: "Your opponents can't cast spells during combat. Whenever a creature you control deals
//! combat damage to a player, goad each creature that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("MarisiBreakerOfTheCoil.MarisiBreakerOfTheCoilSpellEffect", Rule::CantCast(cant_cast)),
    Handler::effect("MarisiBreakerOfTheCoil.MarisiBreakerOfTheCoilEffect", apply_goad),
];

fn cant_cast(game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, _face: &CardDef) -> bool {
    seat != cx.controller
        && matches!(
            game.step,
            Some(
                Step::BeginCombat
                    | Step::DeclareAttackers
                    | Step::DeclareBlockers
                    | Step::FirstCombatDamage
                    | Step::CombatDamage
                    | Step::EndCombat
            )
        )
}

fn apply_goad(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let creatures: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            !game.obj(o).phased_out && game.obj(o).controller == player && game.has_type(o, CardType::Creature)
        })
        .map(|o| (o, game.obj(o).zcc))
        .collect();
    for (c, zcc) in creatures {
        game.goaded.push((c, zcc, you));
    }
    Some(())
}

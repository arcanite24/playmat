//! Hand of Vecna: "At the beginning of combat on your turn, equipped creature or a creature you control named Vecna
//! gets +X/+X until end of turn, where X is the number of cards in your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HandOfVecna.HandOfVecnaEffect", apply)];

/// Chooses the equipped creature or a creature you control named Vecna (without targeting), then gives it +X/+X
/// until end of turn where X is the number of cards in your hand
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if game.player(you).hand.is_empty() {
        return Some(());
    }
    let mut chooseable: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| {
            game.obj(*o).controller == you && game.has_type(*o, CardType::Creature) && game.obj(*o).name() == "Vecna"
        })
        .collect();
    if cx.source_on_battlefield(game) {
        if let Some((eq, zcc)) = game.obj(cx.source_id()).attached_to {
            if game.obj(eq).zone == Zone::Battlefield && game.obj(eq).zcc == zcc && !chooseable.contains(&eq) {
                chooseable.push(eq);
            }
        }
    }
    let to_boost = match chooseable.as_slice() {
        [] => return Some(()),
        [one] => *one,
        _ => {
            let chosen = choose_cards(game, d, you, &chooseable, &chooseable, 1, 1, "a creature to give +X/+X to")?;
            let Some(&picked) = chosen.first() else { return Some(()) };
            picked
        }
    };
    let x = game.player(you).hand.len() as i32;
    let e = EffectDef::BoostTargetEffect {
        power: crate::card::Amount::Fixed(x),
        toughness: crate::card::Amount::Fixed(x),
        duration: crate::card::Duration::EndOfTurn,
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(to_boost)]);
    Some(())
}

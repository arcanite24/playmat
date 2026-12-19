//! Rust Elemental: "Flying. At the beginning of your upkeep, sacrifice an artifact other than Rust Elemental. If you
//! can't, tap Rust Elemental and you lose 4 life." (In XMage, RustElementalEffect deals 4 damage to its controller.)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RustElemental.RustElementalEffect", apply)];

/// Forces the controller to sacrifice another artifact they control; if they cannot, taps Rust Elemental and deals
/// 4 damage to the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| o != src && game.obj(o).controller == you && game.has_type(o, CardType::Artifact))
        .collect();
    if !possible.is_empty() {
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, &rule)?;
        if let Some(artifact) = chosen.first().copied() {
            if game.obj(artifact).zone == Zone::Battlefield {
                sacrifice(game, artifact);
            }
        }
    } else {
        if game.obj(src).zone == Zone::Battlefield {
            tap(game, src);
        }
        deal_damage(game, src, Target::Player(you), 4, false);
    }
    Some(())
}

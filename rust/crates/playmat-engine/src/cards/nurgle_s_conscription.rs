//! Nurgle's Conscription: "Put target creature card from an opponent's graveyard onto the battlefield tapped under
//! your control, then exile that player's graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NurglesConscription.NurglesConscriptionEffect", apply)];

/// Exiles every card remaining in the graveyard of the targeted creature card's owner.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target_obj = cx
        .obj(0)
        .or_else(|| cx.item.targets.iter().flatten().find_map(|t| match t {
            Target::Obj(o) => Some(*o),
            Target::Player(_) => None,
        }));
    let Some(card) = target_obj else {
        return Some(());
    };
    let owner = game.obj(card).owner;
    let gy = game.player(owner).graveyard.clone();
    for c in gy {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Exile);
        }
    }
    Some(())
}

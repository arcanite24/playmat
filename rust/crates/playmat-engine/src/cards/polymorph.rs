//! Polymorph: "Destroy target creature. It can't be regenerated. Its controller reveals cards from the top of their
//! library until they reveal a creature card. The player puts that card onto the battlefield, then shuffles all other
//! cards revealed this way into their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Polymorph.PolymorphEffect", apply)];

/// Reveals cards from the target creature's controller's library until a creature card is revealed, puts that card onto
/// the battlefield, and shuffles if any other cards were revealed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let o = game.obj(target);
    let owner_ctrl = if o.zone == Zone::Battlefield {
        o.controller
    } else {
        game.watch
            .left_battlefield
            .iter()
            .rev()
            .find(|l| l.id == target && l.zcc + 1 == o.zcc)
            .map(|l| l.controller)
            .unwrap_or(o.controller)
    };
    let lib = game.player(owner_ctrl).library.clone();
    if lib.is_empty() {
        return Some(());
    }
    let mut revealed_count = 0usize;
    let mut to_battlefield = None;
    for card in lib {
        revealed_count += 1;
        if game.obj(card).def.is(CardType::Creature) {
            to_battlefield = Some(card);
            break;
        }
    }
    if let Some(card) = to_battlefield {
        enter_battlefield(game, d, card, owner_ctrl, false);
        revealed_count = revealed_count.saturating_sub(1);
    }
    if revealed_count > 0 {
        let mut library = std::mem::take(&mut game.player_mut(owner_ctrl).library);
        game.rng.shuffle(&mut library);
        game.player_mut(owner_ctrl).library = library;
    }
    Some(())
}

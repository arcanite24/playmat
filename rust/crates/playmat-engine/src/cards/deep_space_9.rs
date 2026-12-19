//! Deep Space 9: "When Deep Space 9 enters and at the beginning of your upkeep, exile the top four cards of your
//! library. Put all permanent cards exiled this way onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DeepSpace9.DeepSpace9Effect", apply)];

/// Exiles the top four cards of the controller's library, then puts all permanent cards still in exile from among
/// them onto the battlefield under the controller's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(4).copied().collect();
    for &c in &top {
        game.move_to(c, Zone::Exile);
    }
    let permanents: Vec<ObjId> = top
        .into_iter()
        .filter(|&c| game.obj(c).zone == Zone::Exile && game.obj(c).def.is_permanent_card())
        .collect();
    if !permanents.is_empty() && !put_cards(game, d, you, &permanents, crate::card::PutCards::Battlefield) {
        return None;
    }
    Some(())
}

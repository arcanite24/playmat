//! Visions of Dread: "Target opponent puts a creature card of their choice from their graveyard onto the battlefield
//! under your control. Flashback {8}{B}{B}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VisionsOfDread.VisionsOfDreadEffect", apply)];

/// Has the targeted opponent choose a creature card from their graveyard and puts it onto the battlefield under the
/// spell's controller's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .player(opp)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        opp,
        &creatures,
        &creatures,
        1,
        1,
        "Choose a creature card from your graveyard",
    )?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Graveyard {
            put_onto_battlefield(game, d, card, you);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}

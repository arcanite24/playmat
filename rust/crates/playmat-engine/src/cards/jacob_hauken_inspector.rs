//! Jacob Hauken, Inspector: "{T}: Draw a card, then exile a card from your hand face down. You may look at that card
//! for as long as it remains exiled."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JacobHaukenInspector.JacobHaukenInspectorExileEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    dredge_or_draw(game, d, controller, 1);
    let hand = game.player(controller).hand.clone();
    if !hand.is_empty() {
        let rule_text = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, controller, &hand, &hand, 1, 1, &rule_text)?;
        if let Some(&card) = chosen.first() {
            game.move_to(card, Zone::Exile);
            if game.obj(card).zone == Zone::Exile {
                let o = game.obj_mut(card);
                o.exiled_with = Some(cx.source);
                o.exiled_face_down = true;
                o.face_down = true;
            }
        }
    }
    Some(())
}

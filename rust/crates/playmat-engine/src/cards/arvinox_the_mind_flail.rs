//! Arvinox, the Mind Flail: "At the beginning of your end step, exile the bottom card of each opponent's library face
//! down. For as long as those cards remain exiled, you may look at them, you may cast permanent spells from among them,
//! and you may spend mana as though it were mana of any color to cast those spells."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ArvinoxTheMindFlail.ArvinoxTheMindFlailExileEffect", apply)];

/// Exiles the bottom card of each opponent's library face down and lets you cast nonland permanent spells from among
/// them for as long as they remain exiled, spending mana of any color.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards = Vec::new();
    for opp in game.opponents_of(you) {
        if let Some(&card) = game.player(opp).library.last() {
            cards.push(card);
        }
    }
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.exiled_for_source.push((cx.source.0, cx.source.1, c));
            let can_cast = {
                let def = &game.obj(c).def;
                def.is_permanent_card() && !def.is(CardType::Land)
            };
            let o = game.obj_mut(c);
            o.exiled_face_down = true;
            if can_cast {
                o.may_play = Some((you, u32::MAX));
                o.may_play_end_step = false;
                o.may_play_while = None;
                o.any_mana = true;
                o.cast_only = true;
            }
        }
    }
    Some(())
}

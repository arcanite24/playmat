//! Ryan Sinclair: "Whenever Ryan attacks, exile cards from the top of your library until you exile a nonland card.
//! You may cast the exiled card without paying its mana cost if it's a spell with mana value less than or equal to
//! Ryan's power. Put the exiled cards not cast this way on the bottom of your library in a random order. Doctor's
//! companion"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RyanSinclair.RyanSinclairEffect", apply)];

/// Exiles cards from the top of the library until a nonland card is exiled, optionally casts it for free if its mana
/// value is at most Ryan's power, then puts all remaining exiled cards on the bottom of the library in random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut exiled = Vec::new();
    let mut found = None;
    let lib = game.player(you).library.clone();
    for c in lib {
        exiled.push(c);
        game.move_to(c, Zone::Exile);
        if !game.obj(c).is(CardType::Land) {
            found = Some(c);
            break;
        }
    }
    if let Some(card) = found {
        let power = game.power_toughness(src).0;
        let mv = game.obj(card).def.mana_value() as i32;
        if game.obj(card).zone == Zone::Exile && mv <= power {
            let msg = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
            if choose_use(game, d, you, &msg)? {
                cast_free(game, d, you, card);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    exiled.retain(|&c| game.obj(c).zone == Zone::Exile);
    if !exiled.is_empty() && !put_cards(game, d, you, &exiled, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}

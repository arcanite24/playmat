//! Scrying Sheets: "{1}{S}, {T}: Look at the top card of your library. If that card is snow, you may reveal it and
//! put it into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScryingSheets.ScryingSheetsEffect", apply)];

/// Looks at the top card of your library. If it is snow, offers to reveal it and put it into your hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    game.looked_at.push(crate::state::LookedAt {
        viewer: you,
        source: src,
        zcc,
        bare: false,
        cards: vec![card],
    });
    if game.is_snow(card) {
        let message = format!("Reveal {} and put it into your hand?", log::object(game, card));
        if choose_use(game, d, you, &message)? {
            game.move_to(card, Zone::Hand);
            game.revealed.push(crate::state::Revealed {
                source: src,
                zcc,
                paren: false,
                cards: vec![(card, Zone::Library)],
            });
        }
    }
    Some(())
}

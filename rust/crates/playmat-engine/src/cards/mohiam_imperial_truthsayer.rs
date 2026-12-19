//! Mohiam, Imperial Truthsayer: "At the beginning of your end step, you may pay {2}. When you do, exile the top card
//! of two target players' libraries. For each nonland card exiled this way, its owner loses life equal to its mana
//! value and it becomes plotted."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MohiamImperialTruthsayer.MohiamImperialTruthsayerEffect", apply)];

/// Exiles the top card of each targeted player's library; for each nonland card, its owner loses life equal to its
/// mana value and the card becomes plotted.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let players: Vec<Seat> = cx
        .legal
        .first()
        .map(|ts| ts.iter().filter_map(|t| if let Target::Player(p) = t { Some(*p) } else { None }).collect())
        .unwrap_or_default();
    let src = cx.source_id();
    for p in players {
        let Some(card) = game.player(p).library.first().copied() else { continue };
        if game.has_type(card, CardType::Land) {
            game.move_to(card, Zone::Exile);
            continue;
        }
        let mv = game.obj(card).def.mana_value() as i32;
        lose_life_by(game, p, mv, Some(src), false);
        plot_card(game, card);
    }
    Some(())
}

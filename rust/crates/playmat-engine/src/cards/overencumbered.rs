//! Overencumbered: "Enchant opponent. When Overencumbered enters, enchanted opponent creates a Clue token, a Food
//! token, and a Junk token. At the beginning of combat on enchanted opponent's turn, that player may pay {1} for each
//! artifact they control. If they don't, creatures can't attack this combat."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Overencumbered.OverencumberedTokenEffect", apply)
        .tokens(&["ClueArtifactToken", "FoodToken", "JunkToken"]),
];

/// The enchanted opponent creates a Clue token, a Food token, and a Junk token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let o = game.obj(src);
    let Some(opp) = (if o.zone == Zone::Battlefield { o.attached_to_player } else { o.lki_attached_to_player }) else {
        return Some(());
    };
    for token in cx.tokens {
        let e = EffectDef::CreateTokenEffect {
            token: token.clone(),
            amount: Amount::Fixed(1),
            tapped_and_attacking: false,
            tapped: false,
            attacking: false,
            sacrifice_at_end_of_combat: false,
            sacrifice_at_next_end_step: false,
            haste_until_end_of_turn: false,
            also: None,
            attach_source: None,
        };
        cx.run_as(game, d, &[e], opp);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

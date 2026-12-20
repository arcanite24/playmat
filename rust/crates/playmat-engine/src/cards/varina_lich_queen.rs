//! Varina, Lich Queen: "Whenever you attack with one or more Zombies, draw that many cards, then discard that many
//! cards. You gain that much life. {2}, Exile two cards from your graveyard: Create a tapped 2/2 black Zombie creature
//! token."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "VarinaLichQueen.VarinaLichQueenTriggeredAbility",
        r#"new AttacksWithCreaturesTriggeredAbility(Zone.BATTLEFIELD, new VarinaLichQueenEffect(), 1, new FilterControlledPermanent(SubType.ZOMBIE, "a Zombie you control"), true)"#,
        any_batch,
    ),
    Handler::effect("VarinaLichQueen.VarinaLichQueenEffect", apply),
];

/// Draws cards, discards cards, and gains life equal to the number of attacking Zombies snapshotted when the trigger
/// fired (`item.targets[0]`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let n = cx.item.targets.first().map(|g| g.len()).unwrap_or(0) as i32;
    if n <= 0 {
        return Some(());
    }
    cx.run(
        game,
        d,
        &[
            EffectDef::DrawCardSourceControllerEffect { amount: Amount::Fixed(n) },
            EffectDef::DiscardControllerEffect { amount: Amount::Fixed(n), random: false },
            EffectDef::GainLifeEffect { amount: Amount::Fixed(n) },
        ],
    );
    Some(())
}

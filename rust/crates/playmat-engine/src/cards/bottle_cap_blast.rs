//! Bottle-Cap Blast: "Bottle-Cap Blast deals 5 damage to any target. If excess damage was dealt to a permanent this
//! way, create that many tapped Treasure tokens."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("BottleCapBlast.BottleCapBlastEffect", apply).tokens(&["TreasureToken"])];

/// Deals 5 damage to the target, and if excess damage was dealt to a permanent, creates that many tapped Treasure
/// tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.target(0) else { return Some(()) };
    match target {
        Target::Player(p) => {
            deal_damage(game, cx.source_id(), Target::Player(p), 5, false);
        }
        Target::Obj(o) => {
            if game.obj(o).zone != Zone::Battlefield {
                return Some(());
            }
            let zcc = game.obj(o).zcc;
            let before = game.watch.damage.len();
            deal_damage(game, cx.source_id(), Target::Obj(o), 5, false);
            let excess: i32 = game.watch.damage[before..]
                .iter()
                .filter(|seen| seen.to == Target::Obj(o) && seen.to_zcc == zcc)
                .map(|seen| seen.excess.max(0))
                .sum();
            if excess > 0 {
                if let Some(token) = cx.tokens.first() {
                    let e = crate::card::EffectDef::CreateTokenEffect {
                        token: token.clone(),
                        amount: crate::card::Amount::Fixed(excess),
                        tapped_and_attacking: false,
                        tapped: true,
                        attacking: false,
                        sacrifice_at_end_of_combat: false,
                        sacrifice_at_next_end_step: false,
                        haste_until_end_of_turn: false,
                        also: None,
                        additional_tokens: Vec::new(),
                        attach_source: None,
                    };
                    cx.run(game, d, &[e]);
                }
            }
        }
    }
    Some(())
}

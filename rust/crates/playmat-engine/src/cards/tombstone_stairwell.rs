//! Tombstone Stairwell: "At the beginning of each upkeep, if Tombstone Stairwell is on the battlefield, each player
//! creates a 2/2 black Zombie creature token with haste named Tombspawn for each creature card in their graveyard."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TombstoneStairwell.TombstoneStairwellCreateTokenEffect", create_tokens)
        .tokens(&["TombspawnZombieToken"])];

/// If Tombstone Stairwell is still on the battlefield, each player creates a Tombspawn token for each creature card
/// in their graveyard, recording each token in `game.linked_tokens` for `TombstoneDestroyTokensEffect`.
fn create_tokens(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let seats = game.seats();
    for offset in 0..seats {
        let p = (cx.controller() + offset) % seats;
        let count = game.player(p).graveyard.iter().filter(|&&c| game.has_type(c, CardType::Creature)).count() as i32;
        if count <= 0 {
            continue;
        }
        let before: Vec<ObjId> = game.battlefield.iter().copied().collect();
        cx.run_as(
            game,
            d,
            &[EffectDef::CreateTokenEffect {
                token: token.clone(),
                amount: crate::card::Amount::Fixed(count),
                tapped_and_attacking: false,
                tapped: false,
                attacking: false,
                sacrifice_at_end_of_combat: false,
                sacrifice_at_next_end_step: false,
                haste_until_end_of_turn: false,
                also: None,
                additional_tokens: Vec::new(),
                attach_source: None,
            }],
            p,
        );
        if d.stopped() {
            return None;
        }
        let created: Vec<ObjId> =
            game.battlefield.iter().copied().filter(|id| !before.contains(id) && game.obj(*id).token).collect();
        for id in created {
            let tz = game.obj(id).zcc;
            game.linked_tokens.push((cx.source.0, cx.source.1, id, tz));
        }
    }
    Some(())
}

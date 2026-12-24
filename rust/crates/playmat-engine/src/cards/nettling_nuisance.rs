//! Nettling Nuisance: "Flying. Whenever one or more Faeries you control deal combat damage to a player, that
//! player creates a 4/2 red Pirate creature token with 'This creature can't block.' The token is goaded for the
//! rest of the game."

use super::*;
use crate::card::{Amount, Color, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("NettlingNuisance.NettlingNuisanceEffect", apply)];

/// Creates a 4/2 red Pirate creature token that can't block under the damaged player's control and goads it
/// permanently.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let token = TokenDef {
        name: "Pirate Token".to_string(),
        class: "NettlingNuisancePirateToken".to_string(),
        types: vec![CardType::Creature],
        colors: vec![Color::R],
        subtypes: vec!["Pirate".to_string()],
        power: 4,
        toughness: 2,
        abilities: vec![AbilityDef::CantBlockAbility],
        ..TokenDef::default()
    };
    let first = game.objs.len();
    let e = EffectDef::CreateTokenEffect {
        token,
        amount: Amount::Fixed(1),
        tapped_and_attacking: false,
        tapped: false,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run_as(game, d, &[e], player);
    if d.stopped() {
        return None;
    }
    for i in first..game.objs.len() {
        let id = ObjId(i as u32);
        let o = game.obj(id);
        if o.token && o.zone == Zone::Battlefield {
            let zcc = o.zcc;
            game.goaded.push((id, zcc, usize::MAX));
        }
    }
    Some(())
}

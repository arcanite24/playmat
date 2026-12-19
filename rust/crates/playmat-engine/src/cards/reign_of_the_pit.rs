//! Reign of the Pit: "Each player sacrifices a creature. Create an X/X black Demon creature token with flying, where
//! X is the total power of the creatures sacrificed this way."

use super::*;
use crate::card::TokenDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("ReignOfThePit.ReignOfThePitEffect", apply)];

/// Each player in turn order chooses a creature they control to sacrifice; then all chosen creatures are sacrificed
/// and the controller creates an X/X black Demon token with flying, where X is their total power.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    let mut perms: Vec<ObjId> = Vec::new();
    for i in 0..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                game.obj(id).controller == p
                    && !game.obj(id).phased_out
                    && game.has_type(id, CardType::Creature)
            })
            .collect();
        if !creatures.is_empty() {
            let chosen = choose_cards(game, d, p, &creatures, &creatures, 1, 1, &rule)?;
            perms.extend(chosen);
        }
    }
    let mut total_power = 0;
    for perm_id in perms {
        if game.obj(perm_id).zone == Zone::Battlefield && !game.obj(perm_id).phased_out {
            let power = game.power_toughness(perm_id).0;
            let zcc = game.obj(perm_id).zcc;
            sacrifice(game, perm_id);
            if game.obj(perm_id).zone != Zone::Battlefield || game.obj(perm_id).zcc != zcc {
                total_power += power;
            }
        }
    }
    let token = TokenDef {
        name: "Demon Token".into(),
        class: "mage.game.permanent.token.DemonFlyingToken".into(),
        types: vec![CardType::Creature],
        colors: vec![Color::B],
        subtypes: vec!["Demon".into()],
        power: total_power,
        toughness: total_power,
        abilities: vec![AbilityDef::FlyingAbility],
        ..Default::default()
    };
    cx.create_tokens(game, d, &token, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}

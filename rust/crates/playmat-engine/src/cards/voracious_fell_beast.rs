//! Voracious Fell Beast: "Flying. When Voracious Fell Beast enters, each opponent sacrifices a creature. Create a
//! Food token for each creature sacrificed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("VoraciousFellBeast.VoraciousFellBeastEffect", apply).tokens(&["FoodToken"]),
];

/// Each opponent chooses a creature to sacrifice; sacrifices them all, then creates a Food token for each creature
/// actually sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);
    let mut perms: Vec<ObjId> = Vec::new();
    for k in 1..seats {
        let opp = (you + k) % seats;
        if game.player(opp).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                !game.obj(p).phased_out && game.obj(p).controller == opp && game.has_type(p, CardType::Creature)
            })
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, opp, &creatures, &creatures, 1, 1, &rule)?;
        perms.extend(chosen);
    }
    let mut sac_count = 0i32;
    for perm in perms {
        if game.obj(perm).zone != Zone::Battlefield {
            continue;
        }
        sacrifice(game, perm);
        if game.obj(perm).zone != Zone::Battlefield {
            sac_count += 1;
        }
    }
    if sac_count > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, sac_count);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}

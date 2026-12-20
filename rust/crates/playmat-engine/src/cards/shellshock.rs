//! Shellshock: "For each opponent, choose up to one target creature that player controls. Shellshock deals X damage to
//! each of those creatures. You create a Mutagen token for each creature dealt damage this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Shellshock.ShellshockEffect", apply).tokens(&["MutagenToken"])];

/// Deals X damage to each targeted creature and creates one Mutagen token for each creature actually dealt damage.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    let mut token_count = 0i32;
    for target in cx.legal.iter().flatten() {
        let Target::Obj(perm) = *target else { continue };
        if game.obj(perm).zone != Zone::Battlefield {
            continue;
        }
        if x > 0 && deal_damage(game, cx.source_id(), Target::Obj(perm), x, false) > 0 {
            token_count += 1;
        }
    }
    if token_count > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, token_count);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}

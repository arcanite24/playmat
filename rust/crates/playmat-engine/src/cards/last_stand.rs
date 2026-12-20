//! Last Stand: "Target opponent loses 2 life for each Swamp you control. Last Stand deals damage to target creature
//! equal to the number of Mountains you control. Create a 1/1 green Saproling creature token for each Forest you
//! control. You gain 2 life for each Plains you control. Draw a card for each Island you control, then discard that
//! many cards."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("LastStand.LastStandEffect", apply).tokens(&["SaprolingToken"])];

fn count_land_subtype(game: &Game, you: Seat, subtype: &str) -> i32 {
    game.battlefield
        .iter()
        .filter(|&&p| {
            let o = game.obj(p);
            o.controller == you
                && !o.phased_out
                && game.has_type(p, CardType::Land)
                && game.has_subtype(p, subtype)
        })
        .count() as i32
}

/// Applies each basic land type effect in order using current battlefield counts as each executes.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if let Some(opp) = cx.player(0) {
        let swamps = count_land_subtype(game, you, "Swamp");
        if swamps > 0 {
            lose_life_by(game, opp, swamps * 2, Some(src), false);
        }
    }
    if let Some(creature) = cx.obj(1) {
        if game.obj(creature).zone == Zone::Battlefield {
            let mountains = count_land_subtype(game, you, "Mountain");
            if mountains > 0 {
                deal_damage(game, src, Target::Obj(creature), mountains, false);
            }
        }
    }
    let forests = count_land_subtype(game, you, "Forest");
    if forests > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], forests);
        if d.stopped() {
            return None;
        }
    }
    let plains = count_land_subtype(game, you, "Plains");
    if plains > 0 {
        gain_life(game, you, plains * 2);
    }
    let islands = count_land_subtype(game, you, "Island");
    if islands > 0 {
        dredge_or_draw(game, d, you, islands as usize);
        if d.stopped() {
            return None;
        }
        discard(game, d, you, islands);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

//! Veteran Soldier: "Commander creatures you own have 'Whenever this creature attacks a player, if no opponent has
//! more life than that player, for each opponent, create a 1/1 white Soldier creature token that's tapped and attacking
//! that opponent.'"

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("VeteranSoldier.VeteranSoldierEffect", apply).tokens(&["SoldierToken"])];

/// For each alive opponent, creates a 1/1 white Soldier token tapped and attacking that opponent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let you = cx.controller();
    let def = Arc::new(token.card());
    let copies = token_copies(game, you, &def);
    for opp in game.opponents_of(you) {
        for _ in 0..copies {
            let token_def = made_token(game, you, def.clone());
            let id = game.create_obj(token_def, you, Zone::Library);
            let o = game.obj_mut(id);
            o.token = true;
            o.tapped = true;
            o.trigger_order = (1 << 32) + id.0 as u64;
            enter_battlefield(game, d, id, you, false);
            if d.stopped() {
                return None;
            }
            if game.obj(id).zone == Zone::Battlefield {
                let o = game.obj_mut(id);
                o.tapped = true;
                o.attacking = Some(opp);
                o.attacking_pw = None;
                join_combat(game, id);
            }
        }
    }
    Some(())
}

//! Saw in Half: "Destroy target creature. If that creature dies this way, its controller creates two tokens that are
//! copies of that creature, except their base power is half that creature's power and their base toughness is half that
//! creature's toughness. Round up each time."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SawInHalf.SawInHalfEffect", apply)];

/// Halves a stat rounding up (toward positive infinity).
fn half_round_up(n: i32) -> i32 {
    if n >= 0 {
        (n as u32).div_ceil(2) as i32
    } else {
        n / 2
    }
}

/// Destroys the target creature; if it goes to the graveyard, its controller creates two token copies with half its
/// power and toughness, each rounded up.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = game.obj(target).controller;
    let (power, toughness) = game.power_toughness(target);
    let copied = game.obj(target).copiable();
    destroy(game, target);
    if game.obj(target).zone != Zone::Graveyard {
        return Some(());
    }
    state_based_actions(game);
    let p = half_round_up(power);
    let t = half_round_up(toughness);
    let mut def = (*copied).clone();
    def.remove_pt_cda();
    def.power = p;
    def.toughness = t;
    let def = Arc::new(def);
    for _ in 0..(2 * token_copies(game, controller, &def)) {
        let token_def = made_token(game, controller, def.clone());
        let id = game.create_obj(token_def, controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, controller, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

//! Vhati il-Dal: "{T}: Until end of turn, target creature has base power 1 or base toughness 1."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("VhatiIlDal.VhatiIlDalEffect", apply)];

/// Asks whether to set base power or base toughness to 1 until end of turn for the targeted creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let set_power = choose_use(game, d, cx.controller(), "Set power? (otherwise toughness is set)")?;
    let zcc = game.obj(target).zcc;
    let at = game.timestamp();
    game.base_pt_sets.push(crate::state::BasePtSet {
        id: target,
        zcc,
        power: if set_power { Some(Amount::Fixed(1)) } else { None },
        toughness: if set_power { None } else { Some(Amount::Fixed(1)) },
        source: cx.source_id(),
        controller: cx.controller(),
        x: cx.item.x,
        at,
        until_eot: true,
    });
    Some(())
}

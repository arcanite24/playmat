//! Death Watch: "Enchant creature. When enchanted creature dies, its controller loses life equal to its power and you
//! gain life equal to its toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DeathWatch.DeathWatchEffect", apply)];

/// Uses the dying attached creature's LKI power and toughness. Matches XMage Java's `DeathWatchEffect`: the
/// controller gains life equal to toughness first, then the creature's owner (`creature.getOwnerId()`) loses life
/// equal to power.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(died) = died_enchanted(game, cx) else { return Some(()) };
    let obj = game.obj(died);
    let owner = obj.owner;
    let power = obj.power_lki.unwrap_or(obj.def.power);
    let toughness = obj.toughness_lki.unwrap_or(obj.def.toughness);
    gain_life(game, cx.controller(), toughness);
    lose_life(game, owner, power);
    Some(())
}

/// The object that left the battlefield with this Aura among its attachments, nearest the top of its graveyard when
/// several match.
fn died_enchanted(game: &Game, cx: &EffectCx) -> Option<ObjId> {
    let (aura, zcc) = (cx.source_id(), cx.source.1);
    (0..game.objs.len() as u32)
        .map(ObjId)
        .filter(|o| {
            let c = game.obj(*o);
            c.zone != Zone::Battlefield && c.lki_attachments.iter().any(|(a, z)| *a == aura && (*z == zcc || *z + 1 == zcc))
        })
        .min_by_key(|o| {
            let c = game.obj(*o);
            let yard = &game.player(c.owner).graveyard;
            let from_top = yard.iter().rev().position(|g| g == o).unwrap_or(if c.token { 0 } else { usize::MAX });
            (from_top, std::cmp::Reverse(o.0))
        })
}

//! Rally the Righteous: "Radiance - Untap target creature and each other creature that shares a color with it. Those
//! creatures get +2/+0 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RallyTheRighteous.RallyTheRighteousUntapEffect", untap_apply),
    Handler::continuous(
        "RallyTheRighteous.RallyTheRighteousBoostEffect",
        boost_affects,
        Layer::ModifyPt(boost_pt),
    )
    .on_start(boost_init),
];

fn untap_apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let colors = game.colors(target);
    untap_permanent(game, target);
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            p != target
                && game.has_type(p, CardType::Creature)
                && game.colors(p).iter().any(|c| colors.contains(c))
        })
        .collect();
    for p in others {
        untap_permanent(game, p);
    }
    Some(())
}

fn boost_init(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(target) = cx.target_obj(game, 0) else { return Some(Vec::new()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(Vec::new());
    }
    let colors = game.colors(target);
    let mut out = vec![(Target::Obj(target), game.obj(target).zcc)];
    for &p in game.battlefield.iter() {
        if p != target
            && game.has_type(p, CardType::Creature)
            && game.colors(p).iter().any(|c| colors.contains(c))
        {
            out.push((Target::Obj(p), game.obj(p).zcc));
        }
    }
    Some(out)
}

fn boost_affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let zcc = game.obj(id).zcc;
    cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == zcc)
}

fn boost_pt(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (2, 0)
}

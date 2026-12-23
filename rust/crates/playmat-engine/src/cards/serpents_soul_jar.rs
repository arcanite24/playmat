//! Serpent's Soul-Jar: "Whenever an Elf you control dies, exile it. {T}, Pay 2 life: Until end of turn, you may cast
//! a creature spell from among cards exiled with Serpent's Soul-Jar."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SerpentsSoulJar.SerpentsSoulJarExileEffect", exile_elf),
    Handler::as_though(
        "SerpentsSoulJar.SerpentsSoulJarCastFromExileEffect",
        AsThough::Play(play_one_creature),
    )
    .on_start(snapshot_exiled),
];

fn exile_elf(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let (src, src_zcc) = cx.source;
    for card in cx.objs(0) {
        if game.obj(card).zone != Zone::Graveyard || game.obj(card).token {
            continue;
        }
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.obj_mut(card).exiled_with = Some((src, src_zcc));
            game.exiled_for_source.push((src, src_zcc, card));
        }
    }
    Some(())
}

fn snapshot_exiled(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let src = cx.source;
    let src_zcc = game.obj(src).zcc;
    let cards: Vec<(Target, u32)> = game
        .exiled_for_source
        .iter()
        .filter_map(|&(s, z, c)| {
            if s == src && z == src_zcc && game.obj(c).zone == Zone::Exile {
                Some((Target::Obj(c), game.obj(c).zcc))
            } else {
                None
            }
        })
        .collect();
    Some(cards)
}

fn play_one_creature(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile || cx.targets.is_empty() {
        return None;
    }
    if !face.is(CardType::Creature) || face.is(CardType::Land) {
        return None;
    }
    let all_still_exiled = cx
        .targets
        .iter()
        .all(|(t, zcc)| matches!(t, Target::Obj(o) if game.obj(*o).zone == Zone::Exile && game.obj(*o).zcc == *zcc));
    if !all_still_exiled {
        return None;
    }
    cx.targets.iter().any(|(t, _)| *t == Target::Obj(id)).then(PlayWay::default)
}

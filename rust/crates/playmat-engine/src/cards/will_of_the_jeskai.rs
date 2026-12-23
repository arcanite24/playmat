//! Will of the Jeskai: "Choose one. If you control a commander as you cast this spell, you may choose both instead.
//! * Each player may discard their hand and draw five cards.
//! * Each instant and sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal
//!   to its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WillOfTheJeskai.WillOfTheJeskaiEffect", apply),
    Handler::as_though("WillOfTheJeskai.WillOfTheJeskaiFlashbackEffect", AsThough::Play(play_flashback))
        .on_start(snapshot_instants_sorceries),
];

fn players_in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect()
}

/// Asks each player in turn order whether to discard their hand and draw five; each player who chose yes then
/// discards their hand and draws five cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut wheelers = Vec::new();
    for p in players_in_range(game, you) {
        if choose_use(game, d, p, "Discard your hand and draw five?")? {
            if log::kept(game) {
                log::inform(game, format!("{} chooses to discard their hand and draw five", log::player(p)));
            }
            wheelers.push(p);
        }
    }
    for p in wheelers {
        for c in game.player(p).hand.clone() {
            discard_card(game, p, c);
        }
        dredge_or_draw(game, d, p, 5);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

fn snapshot_instants_sorceries(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let out = game
        .player(cx.controller)
        .graveyard
        .iter()
        .copied()
        .filter(|&id| {
            let def = &game.obj(id).def;
            def.is(CardType::Instant) || def.is(CardType::Sorcery)
        })
        .map(|id| (Target::Obj(id), game.obj(id).zcc))
        .collect();
    Some(out)
}

fn play_flashback(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Graveyard {
        return None;
    }
    let zcc = game.obj(id).zcc;
    if cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == zcc) {
        Some(PlayWay::default())
    } else {
        None
    }
}

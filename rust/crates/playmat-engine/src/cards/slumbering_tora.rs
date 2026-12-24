//! Slumbering Tora: "{2}, Discard a Spirit or Arcane card: Slumbering Tora becomes an X/X Cat artifact creature
//! until end of turn, where X is the discarded card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "SlumberingTora.SlumberingToraEffect",
    is_source,
    Layer::CardType(add_types),
)
.and_layers(&[Layer::Type(add_cat), Layer::SetPt(set_mv_pt)])
.on_start(record_mv)];

/// Records the discarded card's mana value when the activated ability resolves.
fn record_mv(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mv = game
        .resolving_item
        .as_ref()
        .and_then(|i| i.cost_discarded.first())
        .map_or(0, |&c| game.obj(c).def.mana_value() as i32);
    cx.set_left(game, mv);
    Some(Vec::new())
}

fn is_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(cx.source).zone == Zone::Battlefield
}

fn add_types(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact, CardType::Creature]
}

fn add_cat(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Cat".into()]
}

fn set_mv_pt(game: &Game, cx: &StaticCx, _: ObjId) -> (i32, i32) {
    let mv = cx.left(game, 0);
    (mv, mv)
}

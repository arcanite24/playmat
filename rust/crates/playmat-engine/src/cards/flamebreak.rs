//! Flamebreak: "Flamebreak deals 3 damage to each creature without flying and each player. Creatures dealt damage this
//! way can't be regenerated this turn." (`FlamebreakCantRegenerateEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "Flamebreak.FlamebreakCantRegenerateEffect",
    Rule::CantRegenerate(cant_regenerate),
)];

fn cant_regenerate(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.zone != Zone::Battlefield {
        return false;
    }
    let target = Target::Obj(id);
    game.watch.damage.iter().any(|d| d.source == cx.source && d.to == target && d.to_zcc == o.zcc && d.amount > 0)
}

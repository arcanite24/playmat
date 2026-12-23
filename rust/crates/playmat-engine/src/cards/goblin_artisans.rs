//! Goblin Artisans: "{T}: Flip a coin. If you win the flip, draw a card. If you lose the flip, counter target
//! artifact spell you control that isn't the target of an ability from another creature named Goblin Artisans."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "GoblinArtisans.GoblinArtisansTarget",
    "new TargetSpell(filterSpell)",
    not_targeted_by_other_artisans,
)];

fn not_targeted_by_other_artisans(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return true };
    let src_zcc = game.obj(src).zcc;
    if !game.stack.iter().any(|i| i.card == id && i.ability.is_none() && i.delayed.is_none()) {
        return false;
    }
    for item in game.stack.iter() {
        if item.ability.is_none() {
            continue;
        }
        let perm = item.card;
        let same_source = perm == src && game.obj(perm).zcc == src_zcc;
        if same_source {
            continue;
        }
        if game.has_type(perm, CardType::Creature)
            && game.obj(perm).name() == "Goblin Artisans"
            && item.targets.iter().flatten().any(|t| *t == Target::Obj(id))
        {
            return false;
        }
    }
    true
}

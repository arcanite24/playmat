//! Wave of Rats: "When Wave of Rats dies, if it dealt combat damage to a player this turn, return it to the
//! battlefield under its owner's control." (`WaveOfRatsDealtDamageToPlayerCondition`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "WaveOfRats.WaveOfRatsDealtDamageToPlayerCondition",
    dealt_combat_damage_to_player,
)];

fn dealt_combat_damage_to_player(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    let expected_zcc = if o.zone == Zone::Battlefield { o.zcc } else { o.zcc.saturating_sub(1) };
    game.watch.damage.iter().any(|d| {
        d.source == source
            && d.source_zcc == expected_zcc
            && d.combat
            && d.amount > 0
            && matches!(d.to, Target::Player(_))
    })
}

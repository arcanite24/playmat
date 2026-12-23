//! Ward of Piety: "{1}{W}: The next 1 damage that would be dealt to enchanted creature this turn is dealt to any
//! target instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "WardOfPiety.WardOfPietyPreventDamageTargetEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(start)];

fn start(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    cx.set_left(game, 1);
    Some(cx.targets.iter().take(1).copied().collect())
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if cx.left(game, 0) <= 0 || ev.amount <= 0 {
        return false;
    }
    let Some((attached, zcc)) = game.obj(cx.source).attached_to else {
        return false;
    };
    if game.obj(attached).zcc != zcc || ev.target != Some(attached) {
        return false;
    }
    match cx.targets.first() {
        Some((Target::Obj(o), tzcc)) => game.obj(*o).zone == Zone::Battlefield && game.obj(*o).zcc == *tzcc,
        Some((Target::Player(p), _)) => !game.player(*p).lost,
        None => false,
    }
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let left = cx.left(game, 0);
    if left <= 0 || ev.amount <= 0 {
        return false;
    }
    let n = ev.amount.min(left);
    cx.set_left(game, left - n);
    let Some((dest, _)) = cx.targets.first().copied() else {
        return false;
    };
    match dest {
        Target::Obj(to) => {
            let mut part = ev.clone();
            part.amount = n;
            redirect_damage(game, &part, to);
        }
        Target::Player(p) => {
            if let Some(s) = ev.source {
                game.damage_applied = Some(ev.applied.clone());
                let life = deal_damage(game, s, Target::Player(p), n, ev.combat);
                if ev.combat && life > 0 {
                    game.redirected_life.push(life);
                }
            }
        }
    }
    if n >= ev.amount {
        ev.amount = 0;
        true
    } else {
        ev.amount -= n;
        false
    }
}

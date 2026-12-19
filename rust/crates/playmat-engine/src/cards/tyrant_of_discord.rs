//! Tyrant of Discord: "When Tyrant of Discord enters, target opponent chooses a permanent they control at random
//! and sacrifices it. If a nonland permanent is sacrificed this way, repeat this process."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TyrantOfDiscord.TyrantOfDiscordEffect", apply)];

/// Matches `java.util.Random.nextDouble()` using the engine's LCG state.
fn next_double(rng: &mut crate::rng::JavaRandom) -> f64 {
    const MULTIPLIER: i64 = 0x5DEECE66D;
    const ADDEND: i64 = 0xB;
    const MASK: i64 = (1 << 48) - 1;
    let mut state = rng.state();
    state = (state.wrapping_mul(MULTIPLIER).wrapping_add(ADDEND)) & MASK;
    let hi = (state >> (48 - 26)) as i32;
    state = (state.wrapping_mul(MULTIPLIER).wrapping_add(ADDEND)) & MASK;
    let lo = (state >> (48 - 27)) as i32;
    rng.set_state(state);
    (((hi as i64) << 27) + lo as i64) as f64 / ((1u64 << 53) as f64)
}

/// Repeatedly makes target opponent sacrifice a permanent at random until a land is sacrificed, none remain, or a
/// sacrifice fails.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    loop {
        let perms: Vec<ObjId> =
            game.battlefield.iter().copied().filter(|&o| game.obj(o).controller == opp).collect();
        if perms.is_empty() {
            log::inform(game, "There is no permanent to sacrifice".into());
            break;
        }
        let idx = (next_double(&mut game.rng) * perms.len() as f64) as usize;
        let perm = perms[idx.min(perms.len() - 1)];
        let name = game.obj(perm).name().to_string();
        let is_land = game.has_type(perm, CardType::Land);
        let zcc = game.obj(perm).zcc;
        sacrifice(game, perm);
        let sacrificed = game.obj(perm).zone != Zone::Battlefield || game.obj(perm).zcc != zcc;
        if !sacrificed {
            log::inform(game, "Couldn't sacrifice a permanent. Stopping the process.".into());
            break;
        }
        if is_land {
            log::inform(game, format!("Land permanent has been sacrificed: {name}. Stopping process."));
            break;
        }
        log::inform(game, format!("Nonland permanent has been sacrificed: {name}. Repeating process."));
    }
    Some(())
}

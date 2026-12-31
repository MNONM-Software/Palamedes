use palamedes_core::Session;

use super::*;

fn tuning() -> Tuning {
    serde_json::from_str(include_str!("../../assets/data/tuning.json")).expect("tuning.json")
}

fn walk(direction: Vec2) -> Actions {
    Actions { direction }
}

/// Walks to the first coin.
fn chase(world: &World) -> Actions {
    let coin = world.coins.iter().next().map(|(_, coin)| coin.position);
    walk(coin.map_or(Vec2::ZERO, |coin| coin - world.player.current()))
}

#[test]
fn a_second_moves_the_declared_speed_also_in_diagonal() {
    let tuning = tuning();
    for direction in [Vec2::X, Vec2::ONE] {
        let mut world = World::new(1);
        for _ in 0..TICKS_PER_SECOND {
            world.step(&walk(direction), &tuning);
        }
        assert!((world.player.current().length() - tuning.speed).abs() < 0.01);
    }
}

#[test]
fn a_coin_is_taken_once_and_another_one_appears() {
    let mut tuning = tuning();
    tuning.coins = 1;
    let mut world = World::new(1);
    world.step(&Actions::default(), &tuning);
    while world.taken == 0 {
        world.step(&chase(&world), &tuning);
    }
    assert_eq!((world.taken, world.coins.count()), (1, 1));
    assert_eq!(world.events, [Event::CoinTaken]);
}

#[test]
fn a_game_repeats_exactly() {
    let mut session = Session::recorded(World::new(7), tuning());
    for _ in 0..20 * TICKS_PER_SECOND {
        let actions = chase(session.simulation());
        session.step_once(actions);
    }
    assert!(session.simulation().taken > 0);
    session.recording().expect("recorded").replay().expect("the same result");
}

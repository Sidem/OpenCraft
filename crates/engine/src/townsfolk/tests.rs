use super::day::{doing, part, starts, Act, Part, SLOT, SLOTS, TABLE};
use super::*;
use crate::action::Action;
use crate::block::{is_door, LIQUID, SOLID, TOWN_DEPOT};
use crate::daytime::{sunlight, START, YEAR_DAYS};
use crate::item::{ItemId, POTATO};
use crate::math::mix32;
use crate::settlements::{raise, KINDS, SPAWN_CLEAR, STAGES};
use crate::sim::PlayerId;
use crate::tests::run_until_ready;
use crate::worldgen::SEA_LEVEL;
use crate::Game;

const SEED: u32 = 2024;
const P: PlayerId = PlayerId(0);

/// A creative world with a town of `kind` grown to `stage`, every house standing on real ground, its chunks loaded
/// and the camera over its depot.
pub(super) fn grown(kind: u8, stage: u8) -> (Game, IVec3) {
    grown_in(SEED, kind, stage)
}

fn grown_in(seed: u32, kind: u8, stage: u8) -> (Game, IVec3) {
    const STEP: i32 = 24;
    let mut g = Game::new_creative(seed, 5);
    run_until_ready(&mut g);
    g.sim.apply(P, Action::Give { item: ItemId::block(TOWN_DEPOT), count: 1 });
    let slot = g.sim.player(P).unwrap().inventory.slots.iter().position(|s| s.count > 0).unwrap() as u8;
    let ring = |r: i32| {
        (-r..=r).flat_map(move |j| (-r..=r).map(move |i| (i, j))).filter(move |c| c.0.abs().max(c.1.abs()) == r)
    };
    let mut sites = (SPAWN_CLEAR / STEP + 1..100).flat_map(ring).map(|(i, j)| (i * STEP, j * STEP));
    let at = loop {
        let (x, z) = sites.next().expect("a site");
        let gen = g.sim.world.generator();
        if g.sim.settlements.site(gen, IVec3::new(x, 0, z)) != Ok(kind) {
            continue;
        }
        let at = IVec3::new(x, gen.height_at(x, z).max(SEA_LEVEL) + 1, z);
        g.sim.apply(P, Action::PlaceBlock { pos: at, slot, facing: 0, against: at - IVec3::new(0, 1, 0) });
        if !g.sim.settlements.towns.is_empty() {
            break at;
        }
    };
    let t = g.sim.settlements.towns.last_mut().expect("founded");
    (t.built, t.due, t.delivered) = (stage, u64::MAX, Vec::new());
    g.sim.step();
    raise(&mut g.sim, 0);
    g.toggle_fly();
    g.teleport(f64::from(at.x) + 0.5, f64::from(at.y) + 12.0, f64::from(at.z) + 0.5);
    run_until_ready(&mut g);
    (g, at)
}

/// The walkable ground of the first town of `g`.
fn ground_of(g: &Game) -> Ground {
    let t = &g.sim.settlements.towns[0];
    let steps: Vec<IVec3> = t.plots.iter().map(|p| p.doorstep(t.pos).0).collect();
    let mut f = Flood::new(&g.sim.world, &g.sim.factory, t.pos, &steps);
    assert!(f.run(&g.sim.world, &g.sim.factory, usize::MAX), "nothing left to reach");
    f.finish()
}

fn people_of(g: &Game) -> Vec<Resident> {
    let t = &g.sim.settlements.towns[0];
    residents(&t.plots, town_seed(t))
}

const MOOD: Mood = Mood { seed: 77, fed: true, rain: false };

#[test]
fn the_day_follows_the_sun_in_every_season() {
    for s in SLOTS..YEAR_DAYS * SLOTS {
        let sun = sunlight(s * SLOT + SLOT / 2 - START) > 0;
        assert_eq!(sun, !matches!(part(s), Part::Night | Part::Evening), "slot {s}");
    }
    for day in 1..YEAR_DAYS {
        let count = |p: Part| (day * SLOTS..(day + 1) * SLOTS).filter(|&s| part(s) == p).count();
        assert_eq!(count(Part::Meal), 2, "noon and the last light of day {day}");
        assert_eq!(count(Part::Evening), 1);
        assert!(count(Part::Day) >= 2, "day {day}");
    }
}

#[test]
fn people_who_meet_agree_on_where_and_with_whom() {
    let people: Vec<Resident> = (0..41)
        .map(|k| Resident { plot: k / 3, bed: (k % 3) as u8, child: k % 3 == 2, seed: mix32(u32::from(k)) })
        .collect();
    let (mut chats, mut out, mut all) = (0, 0, 0);
    for s in SLOTS..9 * SLOTS {
        let day: Vec<_> = (0..people.len()).map(|i| doing(&people, i, s, &MOOD)).collect();
        for d in &day {
            let with: Vec<_> = day.iter().filter(|o| o.act == d.act && o.group == d.group).collect();
            match d.act {
                Act::Chat => {
                    assert_eq!(with.len(), 2, "slot {s}: a chat takes two");
                    assert_ne!(with[0].seat, with[1].seat);
                    chats += 1;
                }
                Act::Meal => assert!(with.len() <= TABLE && with.len() == d.seats as usize),
                Act::Play => assert!(with.len() <= d.seats as usize), // late risers miss it
                _ => {}
            }
        }
        if part(s) == Part::Day {
            all += day.len();
            out += day.iter().filter(|d| !matches!(d.act, Act::Sleep | Act::Home)).count();
        }
        if matches!(part(s), Part::Night) {
            assert!(day.iter().all(|d| d.act == Act::Sleep));
        }
    }
    assert!(chats > 500, "{chats}");
    assert!(out * 100 > all * 80, "{out} of {all} are out by day");
    // Rain sends everyone home.
    let wet = Mood { rain: true, ..MOOD };
    assert!((0..people.len()).all(|i| matches!(doing(&people, i, SLOTS + 9, &wet).act, Act::Home | Act::Sleep)));
}

#[test]
fn a_city_lives_on_real_ground_indoors_at_night_and_never_walks_through_walls() {
    let (g, at) = grown(2, STAGES as u8);
    let (ground, people) = (ground_of(&g), people_of(&g));
    let town = &g.sim.settlements.towns[0];
    let main = part_of(&ground, at, &town.plots[0]).expect("the first house opens");
    let all = people.len();
    let people: Vec<_> =
        people.into_iter().filter(|p| part_of(&ground, at, &town.plots[p.plot as usize]) == Some(main)).collect();
    assert!(people.len() * 10 >= all * 9, "{} of {all} share the streets", people.len());
    let place = Place { town, ground: &ground, part: main, people: &people, mood: MOOD };
    let (mut lived, mut walked) = (0, 0);
    for i in 0..people.len() {
        let mut plan = None;
        for s in SLOTS..2 * SLOTS {
            let Some(next) = place.plan(i, s, plan.as_ref()) else { break };
            for k in 0..150 {
                let m = next.at(starts(s) + f64::from(k) * 0.5);
                let y = ground.height_at(m.x, m.z).unwrap_or_else(|| panic!("{i} off the ground in slot {s}"));
                let cell = IVec3::new(at.x + m.x.floor() as i32, (y + 0.5).floor() as i32, at.z + m.z.floor() as i32);
                for up in 0..2 {
                    let b = g.sim.world.get_block(cell + IVec3::new(0, up, 0)).unwrap();
                    assert!(!SOLID[b as usize] || is_door(b), "{i} inside block {b} in slot {s}");
                    assert!(!LIQUID[b as usize], "{i} in water in slot {s}");
                }
                walked += usize::from(m.walking);
            }
            if part(s) == Part::Night && part(s - 1) == Part::Night {
                let m = next.at(starts(s) + 60.0);
                let (lo, hi) = town.plots[people[i].plot as usize].room(at);
                let cell = (at.x + m.x.floor() as i32, at.z + m.z.floor() as i32);
                assert!((lo.x..=hi.x).contains(&cell.0) && (lo.z..=hi.z).contains(&cell.1), "{i} sleeps at home");
                assert_eq!(m.act, Act::Sleep);
            }
            plan = Some(next);
        }
        lived += usize::from(plan.is_some());
    }
    println!("{lived} of {} people live here, walking {walked} half seconds", people.len());
    assert!(people.len() >= 25, "{} people", people.len());
    assert!(lived == people.len(), "{lived} of {} reach their house", people.len());
    assert!(walked > 5000, "{walked}");
}

/// How many houses of the first town of `g` a player walks to from its depot, climbing at most a block at a time (a
/// jump, or a stair's half), and how many it has.
fn walked_to(g: &Game) -> (usize, usize) {
    const JUMP: f32 = 1.05;
    let (ground, t) = (ground_of(g), &g.sim.settlements.towns[0]);
    let ring = (-3..=3).flat_map(|z| (-3..=3).map(move |x| (x, z)));
    // From the biggest place beside the depot.
    let reach = |from: (i32, i32)| {
        let mut seen = std::collections::HashSet::from([from]);
        let mut todo = vec![from];
        while let Some(c) = todo.pop() {
            for d in crate::factory::DIRS {
                let n = (c.0 + d.x, c.1 + d.z);
                let near = ground.height(c).zip(ground.height(n)).is_some_and(|(a, b)| (a - b).abs() <= JUMP);
                if near && seen.insert(n) {
                    todo.push(n);
                }
            }
        }
        seen
    };
    let seen = ring.filter(|&c| ground.height(c).is_some()).map(reach).max_by_key(|s| s.len()).unwrap_or_default();
    let inside = |p: &crate::settlements::Plot| {
        let (door, out) = p.doorstep(t.pos);
        let floor = door - out * 2 - t.pos;
        seen.contains(&(floor.x, floor.z))
    };
    (t.plots.iter().filter(|p| inside(p)).count(), t.plots.len())
}

#[test]
fn every_house_of_a_town_by_the_water_is_reached_on_foot() {
    for (seed, kind) in [(SEED, 0), (1337, 0), (SEED, 1), (500, 1)] {
        let (there, all) = walked_to(&grown_in(seed, kind, STAGES as u8).0);
        assert!(all >= 8 && there == all, "{there} of {all} houses, seed {seed}, kind {kind}");
    }
}

/// `cargo test -p opencraft-engine sweep_doors -- --ignored --nocapture`: the same over many worlds and every kind.
#[test]
#[ignore]
fn sweep_doors() {
    for (kind, def) in KINDS.iter().enumerate() {
        for seed in [SEED, 1337, 7, 1, 42, 99, 500, 8080] {
            let (g, at) = grown_in(seed, kind as u8, STAGES as u8);
            let (there, all) = walked_to(&g);
            let walks = g.sim.settlements.towns[0].plots.iter().map(|p| p.walk.len());
            println!(
                "{} seed {seed} at {at:?}: {there} of {all} houses, {} steps laid",
                def.name,
                walks.sum::<usize>()
            );
        }
    }
}

#[test]
fn co_op_players_see_the_same_people_and_the_core_never_knows() {
    let (mut g, at) = grown(1, 2);
    g.sim.factory.depot_store(at).unwrap().add(POTATO, 50);
    let (hash, eye) = (g.sim.state_hash(), at.as_vec3() + Vec3::new(0.5, 12.0, 0.5));
    // One player has watched since the morning, the other just arrived: they drew apart only by easing.
    let start = 12 * DAY_TICKS / 24 - START;
    let time = |tick: u64| tick as f64 / f64::from(TICK_RATE);
    let (mut a, mut b) = (Townsfolk::default(), Townsfolk::default());
    for tick in (start..start + 3 * SLOT).step_by(6) {
        a.pack(&mut g.sim, eye, time(tick));
    }
    let (mut seen, mut theirs) = (Vec::new(), Vec::new());
    for tick in (start + 3 * SLOT..start + 3 * SLOT + SLOT / 2).step_by(6) {
        (seen, theirs) = (a.pack(&mut g.sim, eye, time(tick)), b.pack(&mut g.sim, eye, time(tick)));
    }
    assert!(seen.len() >= 8 * FOLK_FLOATS, "{} people", seen.len() / FOLK_FLOATS);
    assert_eq!(seen.len(), theirs.len());
    for (p, q) in seen.chunks(FOLK_FLOATS).zip(theirs.chunks(FOLK_FLOATS)) {
        assert!((p[0] - q[0]).abs() + (p[2] - q[2]).abs() < 0.1, "{p:?} {q:?}");
        assert_eq!(p[8..12], q[8..12], "the same looks");
    }
    assert_eq!(g.sim.state_hash(), hash);
    // Nobody is left once the camera is far away, or the depot is gone.
    assert!(a.pack(&mut g.sim, eye + Vec3::new(400.0, 0.0, 0.0), time(start)).is_empty());
}

/// `cargo test --release -p opencraft-engine bench_townsfolk -- --ignored --nocapture`: how many people each town
/// kind's houses hold and let out, and what a frame and a whole day of them cost.
#[test]
#[ignore]
fn bench_townsfolk() {
    for kind in 0..KINDS.len() as u8 {
        let (mut g, at) = grown(kind, STAGES as u8);
        let t = std::time::Instant::now();
        let ground = ground_of(&g);
        let flood = t.elapsed();
        let people = people_of(&g);
        let town = &g.sim.settlements.towns[0];
        let parts: Vec<_> = people.iter().map(|p| part_of(&ground, at, &town.plots[p.plot as usize])).collect();
        let home = |k: u16| parts.iter().filter(|p| **p == Some(k)).count();
        let biggest = (1..=40).map(home).max().unwrap();
        let place = Place { town, ground: &ground, part: 1, people: &people, mood: MOOD };
        let t = std::time::Instant::now();
        let homes = (0..people.len()).filter(|&i| place.plan(i, SLOTS + 9, None).is_some()).count();
        let plans = t.elapsed() / people.len() as u32;
        let eye = at.as_vec3() + Vec3::new(0.5, 12.0, 0.5);
        let (mut folk, mut worst, mut total) = (Townsfolk::default(), std::time::Duration::ZERO, 0);
        let mut most = 0;
        let begin = std::time::Instant::now();
        for frame in 0..60 * 300u32 {
            g.begin_work();
            let t = std::time::Instant::now();
            let n = folk.pack(&mut g.sim, eye, 18_000.0 + f64::from(frame) / 60.0).len() / FOLK_FLOATS;
            worst = worst.max(t.elapsed());
            most = most.max(n);
            total += 1;
        }
        println!(
            "{}: {} houses, {homes} of {} people planned, {biggest} in one part, {most} shown; flood {flood:?}, a plan {plans:?}, a frame \
             {:?} on average, {worst:?} worst",
            KINDS[kind as usize].name,
            g.sim.settlements.towns[0].plots.len(),
            people.len(),
            begin.elapsed() / total,
        );
    }
}

/// `cargo test -p opencraft-engine townsfolk_world -- --ignored --nocapture` writes `artifacts/demo/Townsfolk.raw`, and
/// the same for a harbour and a river town: a city on a clear late morning with food in its depot and the player in the
/// street.
#[test]
#[ignore]
fn townsfolk_world() {
    for (kind, name) in [(2, "Townsfolk"), (0, "Harbour"), (1, "River Town")] {
        write_world(kind, name);
    }
}

fn write_world(kind: u8, name: &str) {
    let (mut g, at) = grown(kind, STAGES as u8);
    let store = g.sim.factory.depot_store(at).unwrap();
    for item in [POTATO, crate::item::FLOUR, crate::item::CHEESE] {
        store.add(item, 2000);
    }
    let clear = g.weather_ahead(0).max(0.0);
    g.skip_time(clear);
    g.skip_time(((0.4 - g.time_of_day() + 1.0) % 1.0) * g.day_seconds());
    g.teleport(f64::from(at.x) + 6.5, f64::from(at.y) + 4.0, f64::from(at.z) + 6.5);
    g.run_ticks(5);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/demo");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{name}.raw")), g.save()).unwrap();
    println!("{name}: depot at {at:?}, rain {}", g.weather_ahead(0));
}

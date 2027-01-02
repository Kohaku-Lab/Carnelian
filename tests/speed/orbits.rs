//! The README's three distinct bodies in one Rust slice.

const GRAVITY: f64 = 39.478;

struct Body {
    mass: f64,
    x: f64,
    y: f64,
    speed_x: f64,
    speed_y: f64,
}

fn advance(bodies: &mut [Body], time: f64) {
    for i in 0..bodies.len() {
        for j in 0..bodies.len() {
            if i != j {
                let x = bodies[j].x - bodies[i].x;
                let y = bodies[j].y - bodies[i].y;
                let pull = GRAVITY * bodies[j].mass / x.hypot(y).powf(3.0) * time;
                bodies[i].speed_x += x * pull;
                bodies[i].speed_y += y * pull;
            }
        }
    }

    for one in bodies {
        one.x += one.speed_x * time;
        one.y += one.speed_y * time;
    }
}

fn main() {
    let body = |mass, x, speed_y| Body { mass, x, y: 0.0, speed_x: 0.0, speed_y };
    let mut bodies =
        vec![body(1.0, 0.0, 0.0), body(0.000003, 1.0, 6.283), body(0.00095, 5.2, 2.755)];
    for day in 1..366 {
        for _ in 0..1000 {
            advance(&mut bodies, 1.0 / 365_000.0);
        }
        if day % 73 == 0 {
            println!("day {day:3}: the earth is at {:5.2}, {:5.2}", bodies[1].x, bodies[1].y);
        }
    }
}

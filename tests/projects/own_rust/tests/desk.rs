use orders::desk::{by_stage, halves, new_order, opens, pay};
use orders::log::Log;
use orders::model::{Order, Payment, Stage};
use orders::desk::{Answer, Mood, Pair};
use orders::priced::{together, Priced};
use orders::{Board, Desk, Held};

fn order(no: u64, count: i64) -> Order {
    let items = [("pen".to_owned(), count), ("cup".to_owned(), 1)];
    new_order(no, &items.into_iter().collect())
}

#[test]
fn an_order_is_paid_and_summed_up() {
    let (mut order, mut log) = (order(7, 2), Log::new());
    assert_eq!(order.lines[0].item, "pen");
    assert_eq!(halves(&order), Payment::Split(150, 150));

    pay(&mut order, &Payment::Split(100, 200), &mut log);
    assert_eq!((order.stage, log.len()), (Stage::Paid, 1));

    let mut desk = Desk::default();
    assert_eq!(desk.close(&order), 300);
    assert_eq!(desk.last.unwrap().text, "Payment.Split(100, 200)");
}

#[test]
fn a_large_order_costs_less() {
    assert_eq!(Desk::default().close(&order(1, 9)), 900);
}

#[test]
fn rust_uses_all_that_the_file_declares() {
    let (answer, mood) = (Answer::No { reason: "late".to_owned() }, Held(Mood::Bad, 3));
    let board = Board { answer, both: Pair::new(1, 2), mood };
    assert_eq!(board.price(), 6);
    assert_eq!(together(&[std::rc::Rc::new(board)]), 6);
}

#[test]
fn a_variant_is_a_key() {
    let mut orders = vec![order(1, 1), order(2, 1), order(3, 1)];
    orders[1].go_to(Stage::Sent);
    let found = by_stage(&orders);
    assert_eq!(found[&Stage::Open], [1, 3]);
    assert_eq!(found[&Stage::Sent], [2]);
}

#[test]
fn a_type_with_a_private_part_has_its_functions() {
    assert!(opens("box", 7) && !opens("box", 8));
}

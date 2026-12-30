use made::{names, order_again, NewRef, OrderError_};

fn main() {
    println!("{:?}", names(&NewRef::new("a".to_owned())).borrow());
    println!("{:?}", order_again(1).unwrap());

    for n in 2..4 {
        if let Err(error) = made::order(n) {
            let is_order = matches!(error, OrderError_::OrderError(_));
            println!("{error} {is_order}");
        }
    }
}

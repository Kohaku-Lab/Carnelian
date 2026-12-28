use made::{names, order_again, New, OrderErrors};

fn main() {
    println!("{:?}", names(&New::new("a".to_owned())));
    println!("{:?}", order_again(1).unwrap());

    for n in 2..4 {
        if let Err(error) = made::order(n) {
            let is_order = matches!(error, OrderErrors::OrderError(_));
            println!("{error} {is_order}");
        }
    }
}

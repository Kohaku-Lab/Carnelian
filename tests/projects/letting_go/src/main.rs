//! Lets go of a bell in every way of `shelf.crn`. The bell looks at what it was in.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use carnelian_std::Dict;
use letting_go::bell::Bell;
use letting_go::shelf::{self, DoorRef};

type One = Rc<RefCell<Bell>>;

/// How often a bell has rung, and whether what it was in could be read each time.
#[derive(Clone, Default)]
struct Seen(Rc<Cell<(u32, u32)>>);

impl Seen {
    fn look<T>(&self, at: &RefCell<T>) {
        let (rung, read) = self.0.get();
        self.0.set((rung + 1, read + u32::from(at.try_borrow().is_ok())));
    }
}

fn quiet() -> One {
    Rc::new(RefCell::new(Bell::new(|| ())))
}

fn in_door(run: impl Fn(&DoorRef)) -> (u32, u32) {
    let (door, seen) = (DoorRef::new(quiet(), None), Seen::default());
    let loud = |door: &DoorRef, seen: &Seen| {
        let (door, seen) = (door.clone(), seen.clone());
        Rc::new(RefCell::new(Bell::new(move || seen.look(&*door))))
    };
    door.borrow_mut().bell = loud(&door, &seen);
    door.borrow_mut().spare = Some(loud(&door, &seen));
    run(&door);
    let result = seen.0.get();
    std::mem::forget(door);
    result
}

fn in_list(run: impl Fn(&Rc<RefCell<Vec<One>>>)) -> (u32, u32) {
    let (list, seen) = (Rc::new(RefCell::new(Vec::new())), Seen::default());
    for _ in 0..2 {
        let (inner, seen) = (list.clone(), seen.clone());
        list.borrow_mut().push(Rc::new(RefCell::new(Bell::new(move || seen.look(&*inner)))));
    }
    run(&list);
    let result = seen.0.get();
    std::mem::forget(list);
    result
}

fn in_dict(run: impl Fn(&Rc<RefCell<Dict<String, One>>>)) -> (u32, u32) {
    let (dict, seen) = (Rc::new(RefCell::new(Dict::default())), Seen::default());
    let (inner, look) = (dict.clone(), seen.clone());
    let bell = Rc::new(RefCell::new(Bell::new(move || look.look(&*inner))));
    dict.borrow_mut().insert("a".to_owned(), bell);
    run(&dict);
    let result = seen.0.get();
    std::mem::forget(dict);
    result
}

fn main() {
    let other = Rc::new(RefCell::new(vec![quiet()]));
    let entries = Rc::new(RefCell::new(Dict::from_iter([("a".to_owned(), quiet())])));
    let ways: Vec<(&str, Box<dyn Fn() -> (u32, u32)>)> = vec![
        ("door.bell = bell", Box::new(|| in_door(|door| shelf::new_field(door, &quiet())))),
        ("door.spare = None", Box::new(|| in_door(shelf::no_field))),
        ("bells[0] = bell", Box::new(|| in_list(|all| shelf::new_item(all, &quiet())))),
        ("bells[\"a\"] = bell", Box::new(|| in_dict(|all| shelf::new_value(all, &quiet())))),
        ("bells[0:1] = other", Box::new(move || in_list(|all| shelf::new_slice(all, &other)))),
        ("bells[:] = [bells[1]]", Box::new(|| in_list(shelf::shorten))),
        ("bells.pop(0)", Box::new(|| in_list(shelf::remove_at))),
        ("bells.pop()", Box::new(|| in_list(shelf::pop_item))),
        ("bells.pop(\"a\")", Box::new(|| in_dict(shelf::pop_value))),
        ("del bells[\"a\"]", Box::new(|| in_dict(shelf::delete_value))),
        ("del bells[0:1]", Box::new(|| in_list(shelf::delete_slice))),
        ("bells.clear(), list", Box::new(|| in_list(shelf::clear_list))),
        ("bells.clear(), dict", Box::new(|| in_dict(shelf::clear_dict))),
        ("bells.update(other)", Box::new(move || in_dict(|all| shelf::update_dict(all, &entries)))),
    ];

    for (way, run) in ways {
        let (rang, looked) = run();
        println!("{way}	{rang} {looked}");
    }
}

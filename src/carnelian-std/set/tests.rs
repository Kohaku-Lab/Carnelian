use crate::Set;

#[test]
fn members_stay_in_the_order_in_which_they_came() {
    let mut set = Set::from([3, 1, 2, 1]);
    assert_eq!(format!("{set:?}"), "{3, 1, 2}");
    assert!(!set.insert(3) && set.insert(5) && set.remove(&1) && !set.remove(&1));
    assert_eq!(set.into_iter().collect::<Vec<i32>>(), [3, 2, 5]);
}

#[test]
fn two_sets_give_another_one() {
    let (one, other) = (Set::from([1, 2, 3]), Set::from([3, 4, 2]));
    assert_eq!(format!("{:?}", &one | &other), "{1, 2, 3, 4}");
    assert_eq!(format!("{:?}", &one & &other), "{2, 3}");
    assert_eq!(format!("{:?}", &one - &other), "{1}");
    assert_eq!(format!("{:?}", &one ^ &other), "{1, 4}");

    assert_eq!(Set::from([1, 2]), Set::from([2, 1]));
    assert!(Set::from([2, 3]).is_subset(&one) && !one.is_subset(&other));
    assert!(Set::from([2, 3]).is_proper_subset(&one) && !one.is_proper_subset(&one));
    assert!(one.is_superset(&Set::from([1])) && one.is_proper_superset(&Set::from([1])));
    assert!(!one.is_proper_superset(&one) && one.is_disjoint(&Set::from([9])));
}

#[cfg(feature = "indexmap")]
#[test]
fn it_goes_over_to_indexmap_and_back() {
    let set: indexmap::IndexSet<i32> = Set::from([3, 1]).into();
    assert_eq!(set.iter().collect::<Vec<_>>(), [&3, &1]);
    assert_eq!(Set::from(set), Set::<i32>::from([1, 3]));

    let map: indexmap::IndexMap<&str, i32> = crate::Dict::from([("a", 1)]).into();
    assert_eq!(crate::Dict::<&str, i32>::from(map), crate::Dict::from([("a", 1)]));
}

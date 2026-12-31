//! The first extremum by a key evaluated on each visit.

/// The first item wins a tie. Each later key competes only with the winner so far.
pub fn best<K>(old: Option<(K, i64)>, key: K, at: i64, order: impl Fn(&K, &K) -> std::cmp::Ordering) -> Option<(K, i64)> {
    if let Some((previous, _)) = &old {
        if !order(&key, previous).is_lt() { return old; }
    }
    Some((key, at))
}

/// The winning position, or a stop where the empty input was given.
pub fn winner<K>(best: Option<(K, i64)>, line: u32) -> i64 {
    match best {
        Some((_, at)) => at,
        None => panic!("{FILE}:{line}: the list is empty"),
    }
}

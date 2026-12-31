//! Stable ordering by a one-way question.

/// The first run and binary insertions keep comparisons observable on short inputs.
pub fn by_less<T>(items: &mut [T], reverse: bool, less: impl Fn(&T, &T) -> bool) {
    if reverse { items.reverse(); }
    if items.len() >= 64 {
        by_position(items, less);
    } else {
        let first = run(items, &less);
        for end in first..items.len() {
            let (mut low, mut high) = (0, end);
            while low < high {
                let mid = (low + high) / 2;
                if less(&items[end], &items[mid]) { high = mid; } else { low = mid + 1; }
            }

            items[low..=end].rotate_right(1);
        }
    }
    if reverse { items.reverse(); }
}

/// A later item comes first only when it is strictly smaller.
fn by_position<T>(items: &mut [T], less: impl Fn(&T, &T) -> bool) {
    let mut from: Vec<_> = (0..items.len()).collect();
    from.sort_unstable_by(|&a, &b| {
        let order = a.cmp(&b);
        if a != b && less(&items[a.max(b)], &items[a.min(b)]) { order.reverse() } else { order }
    });

    for start in 0..from.len() {
        let mut at = start;
        while from[at] != start {
            let next = std::mem::replace(&mut from[at], at);
            items.swap(at, next);
            at = next;
        }
        from[at] = at;
    }
}

/// The length of the initial ordered stretch, with equal parts in their original order.
fn run<T>(items: &mut [T], less: impl Fn(&T, &T) -> bool) -> usize {
    let mut n = 1;
    while n < items.len() && !less(&items[n], &items[n - 1]) { n += 1; }
    if n >= items.len() || (n > 1 && less(&items[0], &items[n - 1])) { return n; }
    items[..n].reverse();

    let mut equal = n;
    n += 1;
    while n < items.len() {
        if less(&items[n], &items[n - 1]) {
            items[equal..n].reverse();
            equal = n;
        } else if less(&items[n - 1], &items[n]) { break; }
        n += 1;
    }

    items[equal..n].reverse();
    items[..n].reverse();
    while n < items.len() && !less(&items[n], &items[n - 1]) { n += 1; }
    n
}

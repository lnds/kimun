use super::*;

use std::collections::HashSet;
use std::sync::Mutex;

#[test]
fn results_come_in_the_order_of_the_items() {
    let items: Vec<usize> = (0..200).collect();
    for threads in [1, 2, 8] {
        let doubled = each_on(threads, &items, |n| n * 2);
        assert_eq!(doubled, items.iter().map(|n| n * 2).collect::<Vec<_>>());
    }
}

#[test]
fn every_item_is_worked_once() {
    let items: Vec<usize> = (0..100).collect();
    let seen = Mutex::new(Vec::new());
    each_on(4, &items, |n| seen.lock().unwrap().push(*n));
    let seen = seen.into_inner().unwrap();
    assert_eq!(seen.len(), items.len());
    assert_eq!(seen.into_iter().collect::<HashSet<_>>().len(), items.len());
}

#[test]
fn no_items_give_no_results() {
    let none: Vec<usize> = Vec::new();
    assert!(each(&none, |n| *n).is_empty());
    assert!(each_on(0, &none, |n| *n).is_empty());
}

#[test]
fn more_threads_than_items_work_them_all() {
    assert_eq!(each_on(16, &[1, 2, 3], |n| n + 1), vec![2, 3, 4]);
}

#[test]
fn the_work_is_spread_over_several_threads() {
    let items: Vec<usize> = (0..8).collect();
    let barrier = std::sync::Barrier::new(2);
    // Two of the items wait for each other: on one thread this would hang.
    let ids = each_on(2, &items, |n| {
        if *n < 2 {
            barrier.wait();
        }
        thread::current().id()
    });
    assert_eq!(ids.into_iter().collect::<HashSet<_>>().len(), 2);
}

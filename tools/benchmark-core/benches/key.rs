use std::collections::HashSet;

use divan::{Bencher, black_box};
use yew::virtual_dom::Key;

fn main() {
    divan::main();
}

const LEN: u64 = 1000;

/// Ids as a database sequence hands them out.
fn small_ids() -> Vec<u64> {
    (1..=LEN).collect()
}

/// 19-digit ids, as snowflake-style generators produce.
fn large_ids() -> Vec<u64> {
    (0..LEN)
        .map(|i| 1_700_000_000_000_000_000 + i * 7919)
        .collect()
}

fn short_strings() -> Vec<String> {
    (0..LEN).map(|i| format!("item-{i}")).collect()
}

/// 36 bytes, the length of a hyphenated UUID.
fn long_strings() -> Vec<String> {
    (0..LEN)
        .map(|i| format!("00000000-0000-4000-8000-{i:012}"))
        .collect()
}

fn keys<T: Clone + Into<Key>>(values: &[T]) -> Vec<Key> {
    values.iter().cloned().map(Into::into).collect()
}

fn bench_create<T: Clone + Into<Key>>(bencher: Bencher, values: Vec<T>) {
    bencher
        .with_inputs(|| values.clone())
        .bench_local_values(|values| {
            for value in values {
                black_box(Into::<Key>::into(value));
            }
        });
}

/// Compares two lists holding equal keys, as a re-render of an unchanged list does.
fn bench_eq(bencher: Bencher, a: Vec<Key>, b: Vec<Key>) {
    bencher.bench_local(|| a.iter().zip(&b).filter(|(a, b)| a == b).count());
}

/// Builds the set that the keyed diff uses to match moved items.
fn bench_hash_set(bencher: Bencher, keys: Vec<Key>) {
    bencher.bench_local(|| {
        let set: HashSet<&Key> = keys.iter().collect();
        keys.iter().filter(|key| set.contains(key)).count()
    });
}

#[divan::bench]
fn create_small_ids(bencher: Bencher) {
    bench_create(bencher, small_ids());
}

#[divan::bench]
fn create_large_ids(bencher: Bencher) {
    bench_create(bencher, large_ids());
}

#[divan::bench]
fn create_short_strs(bencher: Bencher) {
    let strings = short_strings();
    bencher.bench_local(|| {
        for string in &strings {
            black_box(Key::from(string.as_str()));
        }
    });
}

#[divan::bench]
fn create_long_strs(bencher: Bencher) {
    let strings = long_strings();
    bencher.bench_local(|| {
        for string in &strings {
            black_box(Key::from(string.as_str()));
        }
    });
}

#[divan::bench]
fn eq_small_ids(bencher: Bencher) {
    bench_eq(bencher, keys(&small_ids()), keys(&small_ids()));
}

#[divan::bench]
fn eq_large_ids(bencher: Bencher) {
    bench_eq(bencher, keys(&large_ids()), keys(&large_ids()));
}

#[divan::bench]
fn eq_short_strs(bencher: Bencher) {
    bench_eq(bencher, keys(&short_strings()), keys(&short_strings()));
}

#[divan::bench]
fn eq_long_strs(bencher: Bencher) {
    bench_eq(bencher, keys(&long_strings()), keys(&long_strings()));
}

#[divan::bench]
fn clone_small_ids(bencher: Bencher) {
    let keys = keys(&small_ids());
    bencher.bench_local(|| black_box(keys.clone()));
}

#[divan::bench]
fn clone_long_strs(bencher: Bencher) {
    let keys = keys(&long_strings());
    bencher.bench_local(|| black_box(keys.clone()));
}

#[divan::bench]
fn hash_set_small_ids(bencher: Bencher) {
    bench_hash_set(bencher, keys(&small_ids()));
}

#[divan::bench]
fn hash_set_large_ids(bencher: Bencher) {
    bench_hash_set(bencher, keys(&large_ids()));
}

#[divan::bench]
fn hash_set_long_strs(bencher: Bencher) {
    bench_hash_set(bencher, keys(&long_strings()));
}

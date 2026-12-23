//! This module contains the implementation yew's virtual nodes' keys.

use std::cmp::Ordering;
use std::fmt::{self, Debug, Display, Formatter};
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::rc::Rc;

use crate::html::ImplicitClone;

/// The number of words of an inline key.
///
/// On a 64-bit target this is what a shared string takes anyway, with the padding that aligns
/// its pointer, so a longer inline key is free. On a 32-bit target, which is what a browser
/// runs, every word makes each virtual node bigger and the code that moves it longer. Three is
/// where that was found to cost the least: one word more than a shared string.
const INLINE_WORDS: usize = if cfg!(target_pointer_width = "64") {
    5
} else {
    3
};

/// The longest key, in bytes, that is stored without a heap allocation.
const INLINE_CAPACITY: usize = 4 * INLINE_WORDS;

/// The last byte of an inline key shorter than [`INLINE_CAPACITY`] is this plus its length.
///
/// A key that fills the buffer ends in the last byte of a UTF-8 sequence, which is always
/// below `0xC0`, so the two cases cannot be confused.
const LEN_MARKER: u8 = 0xC0;

/// Every key of up to [`INLINE_CAPACITY`] bytes is `Inline`; only longer keys are `Shared`. A
/// given text therefore has exactly one representation, and two keys in different variants are
/// never equal.
///
/// The tags start at 1, which leaves 0 for the `None` of an `Option<Key>`. Most virtual nodes
/// have no key, and a zero compiles to less code than any other value, because it is stored
/// together with the zeros next to it.
#[repr(u32)]
enum Repr {
    /// The key as UTF-8, followed by zeros and, in the last byte, [`LEN_MARKER`] plus its
    /// length, unless it takes up all [`INLINE_CAPACITY`] bytes.
    ///
    /// The bytes are kept in words so that a key is moved a word at a time. With a byte array,
    /// every move of a key compiles to byte-sized copies.
    Inline([u32; INLINE_WORDS]) = 1,
    Shared(Rc<str>) = 2,
}

/// Represents the (optional) key of Yew's virtual nodes.
///
/// A key is a piece of text. Keys made from other types, such as integers, are the text those
/// values are displayed as, so `Key::from(1_u32)`, `Key::from(1_i64)` and `Key::from("1")` are
/// all equal.
///
/// Keys are cheap to create, clone and compare: short text is stored in the key itself and
/// needs no heap allocation. That is text of up to 12 bytes in a 32-bit program, such as
/// WebAssembly in a browser, and up to 20 bytes in a 64-bit one. Longer text is reference
/// counted.
#[derive(ImplicitClone)]
pub struct Key {
    repr: Repr,
}

impl Key {
    /// `text` must be UTF-8 of at most [`INLINE_CAPACITY`] bytes.
    fn inline(text: &[u8]) -> Self {
        assert!(text.len() <= INLINE_CAPACITY);
        let mut words = [0; INLINE_WORDS];
        let bytes = words.as_mut_ptr().cast::<u8>();
        // SAFETY: `words` is `INLINE_CAPACITY` bytes long, which `text` fits in, and any bytes
        // make a valid `u32`.
        unsafe {
            // Text that takes up all of `words` overwrites the marker.
            bytes
                .add(INLINE_CAPACITY - 1)
                .write(LEN_MARKER + text.len() as u8);
            std::ptr::copy_nonoverlapping(text.as_ptr(), bytes, text.len());
        }
        Self {
            repr: Repr::Inline(words),
        }
    }

    /// The bytes that set this key apart from every other: all of an inline key, padding
    /// included, or the text of a shared key, which is longer than that.
    ///
    /// Always inlined: as a function of its own it returns through memory, which takes more
    /// code than the body.
    #[inline(always)]
    fn bytes(&self) -> &[u8] {
        match &self.repr {
            // SAFETY: a `[u32; N]` is `4 * N` initialized bytes.
            Repr::Inline(words) => unsafe {
                std::slice::from_raw_parts(words.as_ptr().cast(), INLINE_CAPACITY)
            },
            Repr::Shared(key) => key.as_bytes(),
        }
    }

    fn as_str(&self) -> &str {
        match &self.repr {
            Repr::Inline(words) => {
                let bytes = words.as_ptr().cast::<u8>();
                // SAFETY: `inline` filled `words` from a `str`, a `char` or ASCII digits, and
                // marked the length in the last byte if they are not full.
                unsafe {
                    let last = bytes.add(INLINE_CAPACITY - 1).read();
                    let len = if last >= LEN_MARKER {
                        usize::from(last - LEN_MARKER)
                    } else {
                        INLINE_CAPACITY
                    };
                    std::str::from_utf8_unchecked(std::slice::from_raw_parts(bytes, len))
                }
            }
            Repr::Shared(key) => key,
        }
    }
}

impl Clone for Key {
    fn clone(&self) -> Self {
        if let Repr::Shared(key) = &self.repr {
            // The copy made below owns this reference.
            std::mem::forget(Rc::clone(key));
        }
        // SAFETY: an inline key is plain data, and a shared key has just been given the
        // reference that the copy holds.
        unsafe { std::ptr::read(self) }
    }
}

impl Debug for Key {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Key").field("key", &self.as_str()).finish()
    }
}

impl Display for Key {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(self.as_str(), f)
    }
}

impl Deref for Key {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        match (&self.repr, &other.repr) {
            // Compared a word at a time. `key == other` is a call to `memcmp` in a build that
            // is optimized for size.
            (Repr::Inline(key), Repr::Inline(other)) => {
                key.iter().zip(other).fold(0, |diff, (a, b)| diff | (a ^ b)) == 0
            }
            (Repr::Shared(key), Repr::Shared(other)) => **key == **other,
            // Short keys are always inline and long keys are always shared.
            _ => false,
        }
    }
}

impl Eq for Key {}

impl PartialOrd for Key {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Key {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write(self.bytes());
    }
}

impl From<Rc<str>> for Key {
    fn from(key: Rc<str>) -> Self {
        if key.len() <= INLINE_CAPACITY {
            Self::inline(key.as_bytes())
        } else {
            Self {
                repr: Repr::Shared(key),
            }
        }
    }
}

impl From<&'_ str> for Key {
    fn from(key: &'_ str) -> Self {
        if key.len() <= INLINE_CAPACITY {
            Self::inline(key.as_bytes())
        } else {
            Self {
                repr: Repr::Shared(Rc::from(key)),
            }
        }
    }
}

impl From<String> for Key {
    fn from(key: String) -> Self {
        Self::from(key.as_str())
    }
}

impl From<char> for Key {
    fn from(key: char) -> Self {
        Self::inline(key.encode_utf8(&mut [0; 4]).as_bytes())
    }
}

/// Writes `magnitude` in decimal, after a minus sign if `negative`, to the end of `buf` and
/// returns the part written. `buf` must be long enough for it.
macro_rules! write_decimal {
    ($magnitude:expr, $negative:expr, $buf:expr) => {{
        let mut magnitude = $magnitude;
        let mut len = 0;
        let mut slots = $buf.iter_mut().rev();
        for slot in slots.by_ref() {
            *slot = b'0' + (magnitude % 10) as u8;
            magnitude /= 10;
            len += 1;
            if magnitude == 0 {
                break;
            }
        }
        if $negative {
            if let Some(slot) = slots.next() {
                *slot = b'-';
                len += 1;
            }
        }
        $buf.rchunks(len).next().unwrap_or_default()
    }};
}

/// The key for an integer of up to 64 bits, which takes at most 20 characters.
fn key_from_u64(magnitude: u64, negative: bool) -> Key {
    let mut buf = [0; 20];
    let text = write_decimal!(magnitude, negative, buf);
    // SAFETY: `write_decimal` writes ASCII only.
    Key::from(unsafe { std::str::from_utf8_unchecked(text) })
}

/// The key for a 128-bit integer, which can take up to 40 characters.
fn key_from_u128(magnitude: u128, negative: bool) -> Key {
    if let Ok(magnitude) = u64::try_from(magnitude) {
        return key_from_u64(magnitude, negative);
    }
    let mut buf = [0; 40];
    let text = write_decimal!(magnitude, negative, buf);
    // SAFETY: `write_decimal` writes ASCII only.
    Key::from(unsafe { std::str::from_utf8_unchecked(text) })
}

macro_rules! key_impl_from_unsigned {
    ($via:ident: $($type:ty),*) => {$(
        impl From<$type> for Key {
            fn from(key: $type) -> Self {
                $via(key as _, false)
            }
        }
    )*};
}

macro_rules! key_impl_from_signed {
    ($via:ident: $($type:ty),*) => {$(
        impl From<$type> for Key {
            fn from(key: $type) -> Self {
                $via(key.unsigned_abs() as _, key < 0)
            }
        }
    )*};
}

key_impl_from_unsigned!(key_from_u64: u8, u16, u32, u64, usize);
key_impl_from_signed!(key_from_u64: i8, i16, i32, i64, isize);
key_impl_from_unsigned!(key_from_u128: u128);
key_impl_from_signed!(key_from_u128: i128);

#[cfg(test)]
mod tests {
    use std::collections::hash_map::DefaultHasher;

    use super::*;

    fn is_inline(key: &Key) -> bool {
        matches!(key.repr, Repr::Inline(_))
    }

    fn hash_of<T: Hash + ?Sized>(value: &T) -> u64 {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    }

    /// Checks `key` against the text it must stand for.
    #[track_caller]
    fn assert_is(key: Key, text: &str) {
        assert_eq!(&*key, text);
        assert_eq!(key.to_string(), text);
        assert_eq!(key, Key::from(text));
        assert_eq!(key, Key::from(text.to_owned()));
        assert_eq!(key, Key::from(Rc::<str>::from(text)));
        assert_eq!(hash_of(&key), hash_of(&Key::from(text)));
        assert_eq!(is_inline(&key), text.len() <= INLINE_CAPACITY);
    }

    #[test]
    fn size() {
        assert_eq!(size_of::<Key>(), size_of::<Rc<str>>() + 8);
        assert_eq!(size_of::<Option<Key>>(), size_of::<Key>());
    }

    #[test]
    fn no_key_is_zero() {
        let none: Option<Key> = None;
        // SAFETY: the tag of a key is a `u32` at its start, and `None` is a value of it.
        assert_eq!(unsafe { std::ptr::from_ref(&none).cast::<u32>().read() }, 0);
    }

    #[test]
    fn text_of_every_length_round_trips() {
        for len in 0..=3 * INLINE_CAPACITY {
            assert_is(Key::from("k".repeat(len)), &"k".repeat(len));
        }
        assert_is(Key::from("ключ-鍵-🔑"), "ключ-鍵-🔑");
        assert_is(Key::from("nul\0inside"), "nul\0inside");
    }

    #[test]
    fn capacity_boundary() {
        let longest_inline = "x".repeat(INLINE_CAPACITY);
        let shortest_shared = "x".repeat(INLINE_CAPACITY + 1);
        assert!(is_inline(&Key::from(longest_inline.as_str())));
        assert!(!is_inline(&Key::from(shortest_shared.as_str())));
        assert!(is_inline(&Key::from(Rc::<str>::from(longest_inline))));
        assert!(!is_inline(&Key::from(Rc::<str>::from(shortest_shared))));
    }

    #[test]
    fn long_rc_str_is_not_copied() {
        let text: Rc<str> = Rc::from("a key that is longer than the inline capacity");
        let key = Key::from(text.clone());
        assert_eq!(Rc::strong_count(&text), 2);
        assert_eq!(key.clone(), key);
        assert_eq!(Rc::strong_count(&text), 2);
    }

    #[test]
    fn integers_are_their_decimal_text() {
        macro_rules! check {
            ($($type:ty),*) => {$(
                for value in [
                    <$type>::MIN,
                    <$type>::MIN + 1,
                    <$type>::MAX,
                    <$type>::MAX - 1,
                    <$type>::MAX / 2,
                    0,
                    1,
                    9,
                    10,
                    99,
                    100,
                ] {
                    assert_is(Key::from(value), &value.to_string());
                }
            )*};
        }
        check!(
            u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize
        );

        for value in [-1_i128, -10, i64::MIN.into(), i128::from(u64::MAX) + 1] {
            assert_is(Key::from(value), &value.to_string());
        }
        for exponent in 0..=38 {
            let value = 10_u128.pow(exponent);
            assert_is(Key::from(value), &value.to_string());
            assert_is(Key::from(value - 1), &(value - 1).to_string());
        }
    }

    #[test]
    fn integers_are_inline_when_they_fit() {
        for value in [0, 9, 10, u64::from(u32::MAX), 999_999_999_999, u64::MAX] {
            let key = Key::from(value);
            assert_eq!(is_inline(&key), value.to_string().len() <= INLINE_CAPACITY);
            assert_eq!(key, Key::from(u128::from(value)));
        }
        assert!(!is_inline(&Key::from(u128::MAX)));
        assert!(!is_inline(&Key::from(i128::MIN)));
    }

    #[test]
    fn shared_keys_are_compared_by_text_and_released() {
        let text: Rc<str> = Rc::from("a key that is longer than the inline capacity");
        let a = Key::from(text.clone());
        let b = Key::from(&*text);
        assert_eq!(a, b);
        assert_eq!(hash_of(&a), hash_of(&b));
        assert_ne!(a, Key::from(text.to_uppercase()));
        let c = a.clone();
        assert_eq!(Rc::strong_count(&text), 3);
        drop(a);
        drop(c);
        assert_eq!(Rc::strong_count(&text), 1);
        assert_eq!(&*b, &*text);
    }

    #[test]
    fn chars() {
        for value in ['a', '0', 'é', '鍵', '🔑', '\0', char::MAX] {
            assert_is(Key::from(value), &value.to_string());
        }
    }

    #[test]
    fn equal_across_source_types() {
        assert_eq!(Key::from(0_u64), Key::from("0"));
        assert_eq!(Key::from(7_u8), Key::from(7_i128));
        assert_eq!(Key::from('7'), Key::from(7_usize));
        assert_eq!(Key::from(-7_i8), Key::from("-7"));
    }

    #[test]
    fn different_text_is_never_equal() {
        let texts = [
            String::new(),
            "\0".into(),
            "\0\0".into(),
            "0".into(),
            "00".into(),
            "-0".into(),
            "a".into(),
            "a\0".into(),
            "x".repeat(INLINE_CAPACITY - 1),
            "x".repeat(INLINE_CAPACITY),
            "x".repeat(INLINE_CAPACITY + 1),
            "x".repeat(INLINE_CAPACITY) + "y",
            "y".repeat(INLINE_CAPACITY + 1),
        ];
        for (i, a) in texts.iter().enumerate() {
            for (j, b) in texts.iter().enumerate() {
                assert_eq!(
                    Key::from(a.as_str()) == Key::from(b.as_str()),
                    i == j,
                    "{a:?} and {b:?}"
                );
            }
        }
    }

    #[test]
    fn ordered_like_text() {
        let mut texts = vec![
            String::new(),
            "\0".into(),
            "10".into(),
            "9".into(),
            "-1".into(),
            "a".into(),
            "ab".into(),
            "b".into(),
            "é".into(),
            "a".repeat(INLINE_CAPACITY),
            "a".repeat(INLINE_CAPACITY + 1),
            "a".repeat(INLINE_CAPACITY) + "b",
            "b".repeat(INLINE_CAPACITY + 5),
        ];
        let mut keys: Vec<Key> = texts.iter().map(|text| Key::from(text.as_str())).collect();
        texts.sort();
        keys.sort();
        assert_eq!(
            keys.iter().map(|key| &**key).collect::<Vec<_>>(),
            texts.iter().map(String::as_str).collect::<Vec<_>>()
        );
    }

    #[test]
    fn html_sets_the_key_of_every_kind_of_tag() {
        use crate::html;

        let tag = "span";
        for (node, key) in [
            (html! { <div key="a" /> }, Some("a")),
            (html! { <input key=1 /> }, Some("1")),
            (html! { <textarea key={-2} /> }, Some("-2")),
            (html! { <@{tag} key='d' /> }, Some("d")),
            (html! { <@{"input"} key={"e".to_owned()} /> }, Some("e")),
            (
                html! { <@{"textarea"} key={u64::MAX} /> },
                Some("18446744073709551615"),
            ),
            (html! { <div /> }, None),
            (html! { <input /> }, None),
            (html! { <textarea /> }, None),
            (html! { <@{tag} /> }, None),
        ] {
            assert_eq!(node.key().map(|key| &**key), key);
        }
    }

    #[test]
    fn debug_shows_the_text() {
        assert_eq!(format!("{:?}", Key::from(12_u8)), r#"Key { key: "12" }"#);
    }
}

#[cfg(all(target_arch = "wasm32", not(target_os = "wasi")))]
#[cfg(test)]
mod wasm_test {
    use std::rc::Rc;

    use wasm_bindgen_test::{wasm_bindgen_test as test, wasm_bindgen_test_configure};

    use crate::html;

    wasm_bindgen_test_configure!(run_in_browser);

    #[test]
    fn all_key_conversions() {
        let _ = html! {
            <key="string literal">
                <img key={"String".to_owned()} />
                <p key={Rc::<str>::from("rc")}></p>
                <key='a'>
                    <p key=11_usize></p>
                    <p key=12_u8></p>
                    <p key=13_u16></p>
                    <p key=14_u32></p>
                    <p key=15_u64></p>
                    <p key=16_u128></p>
                    <p key=21_isize></p>
                    <p key=22_i8></p>
                    <p key=23_i16></p>
                    <p key=24_i32></p>
                    <p key=25_i128></p>
                </>
            </>
        };
    }
}

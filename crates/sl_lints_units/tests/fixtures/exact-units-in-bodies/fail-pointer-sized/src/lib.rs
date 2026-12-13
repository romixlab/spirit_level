//! A length is a `usize`, which `exact_units` does not store.

pub fn total(buf: &[u8]) {
    let sent_bytes = buf.len();
    let each = |chunk_bytes: usize| chunk_bytes;
    each(sent_bytes);
}

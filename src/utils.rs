use lib_unknown::rand::core::fill_bytes;

pub fn rand_bytes(len: usize) -> String {
    let mut bytes = vec![0u8; len];
    fill_bytes(&mut bytes);
    bytes
        .iter()
        .map(|b| format!("0x{b:02X}"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[allow(unused)]
pub fn rand_words(len: usize) -> String {
    let mut bytes = vec![0u8; len * 4];
    fill_bytes(&mut bytes);
    let words = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| format!("0x{:08X}", u32::from_le_bytes(*c)))
        .collect::<Vec<_>>()
        .join(", ");
    format!(".4byte {words}")
}

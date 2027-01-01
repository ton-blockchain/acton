pub(super) fn byte_to_line_col(source: &str, byte_offset: usize) -> Option<(u32, u32)> {
    let mut line = 0u32;
    let mut col = 0u32;
    let mut current_byte = 0usize;

    for (i, ch) in source.char_indices() {
        if i >= byte_offset {
            return Some((line, col));
        }

        if ch == '\n' {
            line += 1;
            col = 0;
        } else {
            col += 1;
        }
        current_byte = i;
    }

    // If we reach the end, return the last position
    if current_byte < byte_offset && byte_offset <= source.len() {
        Some((line, col + (byte_offset - current_byte) as u32))
    } else {
        None
    }
}

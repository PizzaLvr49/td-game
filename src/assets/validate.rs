pub fn is_valid_asset_id_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '/'
}

pub fn is_valid_asset_id(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }

    if s.starts_with('/') || s.ends_with('/') {
        return false;
    }

    if s.contains("//") {
        return false;
    }

    s.chars().all(is_valid_asset_id_char)
}

pub fn is_valid_datapack_id_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

pub fn is_valid_datapack_id(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }

    s.chars().all(is_valid_datapack_id_char)
}

fn hit(h: &Health) -> i32 {
    h.current
}

#[cfg(test)]
mod tests {
    fn set(h: &mut Health) {
        h.current = 1;
    }
}

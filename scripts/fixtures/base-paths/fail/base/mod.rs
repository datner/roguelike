#[cfg(test)]
mod tests {
    fn t() {}
}

pub fn go() {
    crate::rules::run();
    crate::shim::run();
}

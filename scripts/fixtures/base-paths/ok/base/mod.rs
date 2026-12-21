use crate::rules;

// crate::rules::run() in a comment is not a path.
pub fn go() {
    rules::run();
    crate::base::helper();
}

pub fn helper() {}

pub enum Kind {
    #[cfg(test)]
    Test(crate::rules::Marker),
}

#[cfg(test)]
mod tests {
    #[test]
    fn runs() {
        crate::rules::run();
        crate::shim::run();
    }
}

fn main() {
    println!("ci test");
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_ci_runs_tests() {
        assert_eq!(std::env::consts::ARCH, "aarch64");
    }
}

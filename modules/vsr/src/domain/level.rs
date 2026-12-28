/// Which network of the effect runs, from the lightest to the heaviest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Low,
    Medium,
    High,
    Ultra,
}

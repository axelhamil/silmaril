/// The port a use case ends on: it states a fact of its domain, and whoever is concerned reacts.
///
/// The module that owns the fact depends on this trait only. A handler of the app implements it, so the module never
/// learns who listens. `publish` runs in the thread of the caller and returns once the reaction is over: its failure is
/// that of the action, to be told to the user.
pub trait Publisher<E>: Send + Sync {
    fn publish(&self, event: E) -> anyhow::Result<()>;
}

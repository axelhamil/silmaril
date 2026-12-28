use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};

/// NVIDIA's libraries keep a few files open for each load of RTX Video, and crash the process at the usual limit of 1024.
pub fn raise_limit() {
    let limit = getrlimit(Resource::Nofile);
    let raised = Rlimit { current: limit.maximum, ..limit };

    if let Err(error) = setrlimit(Resource::Nofile, raised) {
        log::warn!("cannot raise the limit of open files: {error}");
    }
}

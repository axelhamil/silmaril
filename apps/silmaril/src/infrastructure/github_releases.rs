use std::time::Duration;

use anyhow::{Context, ensure};
use serde::Deserialize;
use silmaril_kit::http::client;
use ureq::Agent;

use crate::{
    application::{
        error::{AppError, AppResult},
        ports::release_feed::ReleaseFeed,
    },
    domain::update::version::Version,
};

const LATEST: &str = "https://api.github.com/repos/axelhamil/silmaril/releases/latest";
/// All that GitHub is told, with the address of the computer, which no request can hide.
const USER_AGENT: &str = concat!("silmaril/", env!("CARGO_PKG_VERSION"));
/// For the whole request. No one waits for the answer.
const PATIENCE: Duration = Duration::from_secs(5);
/// The notes of a release come with it.
const LARGEST_ANSWER: u64 = 1 << 20;

/// The public API of GitHub, without an account.
pub struct GithubReleases;

impl ReleaseFeed for GithubReleases {
    fn latest(&self) -> AppResult<Version> {
        let agent = client(PATIENCE).timeout_global(Some(PATIENCE)).https_only(true).build().into();

        ask(&agent, LATEST).and_then(|answer| version_in(&answer)).map_err(AppError::Releases)
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

fn ask(agent: &Agent, address: &str) -> anyhow::Result<String> {
    let mut response = agent
        .get(address)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json")
        .call()
        .context("GitHub gave no release")?;

    response.body_mut().with_config().limit(LARGEST_ANSWER).read_to_string().context("the answer of GitHub was cut")
}

fn version_in(answer: &str) -> anyhow::Result<Version> {
    let release: Release = serde_json::from_str(answer).context("the answer of GitHub is not a release")?;
    ensure!(!release.draft && !release.prerelease, "{} is not meant for everyone yet", release.tag_name);

    let version = release.tag_name.strip_prefix('v').context("the tag does not start with v")?;
    Ok(version.parse()?)
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        thread,
    };

    use super::*;

    fn answer(tag: &str, draft: bool, prerelease: bool) -> String {
        format!(r#"{{"tag_name":"{tag}","draft":{draft},"prerelease":{prerelease},"html_url":"https://example.com"}}"#)
    }

    #[test]
    fn only_a_release_meant_for_everyone_is_taken() {
        assert_eq!(version_in(&answer("v0.2.0", false, false)).expect("a release").to_string(), "0.2.0");

        let refused = [
            answer("v0.2.0", true, false),
            answer("v0.2.0", false, true),
            answer("v0.2.0-rc.1", false, false),
            answer("0.2.0", false, false),
            answer("v0.2.0/../../elsewhere", false, false),
            r#"{"message":"Not Found"}"#.to_owned(),
        ];
        for answer in refused {
            assert!(version_in(&answer).is_err(), "{answer}");
        }
    }

    /// What the documentation says is sent.
    #[test]
    fn the_request_says_nothing_about_the_user() {
        let server = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = server.local_addr().expect("an address");
        let heard = thread::spawn(move || {
            let (mut client, _) = server.accept().expect("a request");
            let lines = BufReader::new(client.try_clone().expect("the same request")).lines();
            let heard: Vec<String> = lines.map_while(Result::ok).take_while(|line| !line.is_empty()).collect();
            client.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}").expect("answered");
            heard
        });

        let agent = client(PATIENCE).build().into();
        assert_eq!(ask(&agent, &format!("http://{address}/latest")).expect("an answer"), "{}");

        let mut heard = heard.join().expect("heard").into_iter().map(|line| line.to_lowercase()).collect::<Vec<_>>();
        heard.sort();
        assert_eq!(
            heard,
            [
                "accept: application/vnd.github+json".to_owned(),
                "get /latest http/1.1".to_owned(),
                format!("host: {address}"),
                format!("user-agent: {USER_AGENT}"),
            ]
        );
    }
}

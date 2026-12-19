//! The links the person reaches, as the Hub lists them to the owner's MCP client: each
//! runner of the n8n repository's links serves `n8n://{link}/status`, which names the
//! linked repository, its tracked branch and whether the person writes it.
use anyhow::{Context, Result};
use rmcp::model::ResourceContents;
use veoveo_hub_sdk::{client::HubClient, hub::LinkName};
use veoveo_types::ResourceUri;

use crate::contract::StatusView;

/// One linked repository and its runner's status.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkedRepository {
    /// The link's name, which names the linked repository's checkout under `$HOME/n8n`.
    pub link: String,
    pub status: StatusView,
}

impl LinkedRepository {
    /// The linked Lore repository.
    pub fn repository(&self) -> Option<&str> {
        self.status.repository.as_deref()
    }
}

/// The link of `uri` when it is a runner's status, `n8n://{link}/status`.
pub fn status_link(uri: &str) -> Option<&str> {
    let link = uri.strip_prefix("n8n://")?.strip_suffix("/status")?;
    LinkName::parse(link).ok().map(|_| link)
}

/// Every linked repository the person reaches now, with its runner's status.
pub async fn repositories(hub: &HubClient) -> Result<Vec<LinkedRepository>> {
    let listed = hub
        .resources()
        .await
        .context("listing the Hub's resources")?;
    let mut repositories = Vec::new();
    for resource in &listed.items {
        let Some(link) = status_link(&resource.uri) else {
            continue;
        };
        let uri = ResourceUri::new(resource.uri.clone())
            .with_context(|| format!("{} is no resource URI", resource.uri))?;
        let read = hub
            .read_resource(&uri)
            .await
            .with_context(|| format!("reading {uri}"))?;
        let text = read
            .contents
            .iter()
            .find_map(|contents| match contents {
                ResourceContents::TextResourceContents { text, .. } => Some(text),
                _ => None,
            })
            .with_context(|| format!("{uri} returned no text"))?;
        let status: StatusView =
            serde_json::from_str(text).with_context(|| format!("{uri} is no n8n status"))?;
        repositories.push(LinkedRepository {
            link: link.to_owned(),
            status,
        });
    }
    repositories.sort_by(|a, b| a.link.cmp(&b.link));
    Ok(repositories)
}

#[cfg(test)]
mod tests {
    #[test]
    fn any_valid_link_names_its_runner_status() {
        for name in [
            "invoice-intake",
            "weather-sync",
            "a",
            "7",
            "sensor--sync",
            &"a".repeat(63),
        ] {
            assert_eq!(
                super::status_link(&format!("n8n://{name}/status")),
                Some(name)
            );
        }
        let too_long = format!("n8n://{}/status", "a".repeat(64));
        assert_eq!(super::status_link(&too_long), None);
        for other in [
            "n8n://status",
            "n8n://invoice-intake/workflows",
            "n8n://a/b/status",
            "n8n://-x/status",
            "time://invoice-intake/status",
            "n8n://Invoice-intake/status",
        ] {
            assert_eq!(super::status_link(other), None, "{other}");
        }
    }
}

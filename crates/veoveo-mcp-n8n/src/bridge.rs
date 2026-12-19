//! Calls and reads from n8n's Veoveo Tool node into other servers. The bridge admits a
//! call or read only of a server whose permissions the server declares in its `uses`, and
//! only with the token of a running run, and makes it through `ServerCalls::for_task` for
//! that run's Task: the Hub exchanges the Task for a token that acts for the run's caller
//! with the permissions the server declared and the caller holds at that moment, and
//! decides each tool and resource.
use std::{collections::BTreeSet, time::Duration};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use veoveo_hub_sdk::{client::HubClient, hosting::ServerCalls, hub::HubToolName};
use veoveo_task::TaskRuntime;
use veoveo_types::{PermissionName, ResourceUri, ServerSlug, TaskId};

use crate::{runs::RUN_TIMEOUT, store::RunStore};

/// How long a call waits for its tool unless the node asks otherwise.
pub const DEFAULT_WAIT: Duration = Duration::from_secs(120);
/// How long a read waits for its resource.
const READ_TIMEOUT: Duration = Duration::from_secs(120);

/// The variable of n8n's environment that names the bridge, `{base}/n8n/bridge/calls`;
/// the bridge lists its tools at `{base}/n8n/bridge/tools`.
pub const BRIDGE_URL: &str = "VEOVEO_BRIDGE_URL";
/// The variable of n8n's environment that holds a person's Computer's token for its
/// bridge; a runner sets none, since each run carries its own.
pub const BRIDGE_TOKEN: &str = "VEOVEO_BRIDGE_TOKEN";

/// The provider permissions n8n's workflows call other servers with, which the server
/// declares in its `uses`: every permission a workflow can sensibly use, and none that
/// carries the `destructive`, `sensitive` or `administer` risk, since a run's token travels
/// in execution data its linked repository's workflow authors can read.
pub const USES: [&str; 18] = [
    "artifact.artifacts.read",
    "artifact.artifacts.write",
    "artifact.grants.write",
    "artifact.releases.write",
    "embedding.embeddings.create",
    "embedding.models.read",
    "media.generations.run",
    "media.models.read",
    "repo.files.read",
    "sim.runs.read",
    "sim.runs.run",
    "thumb.thumbnails.read",
    "time.authorities.read",
    "time.events.write",
    "time.schedules.expand",
    "time.timelines.validate",
    "usd.stages.read",
    "usd.stages.render",
];

/// The permissions of [`USES`].
pub fn uses() -> impl Iterator<Item = PermissionName> {
    USES.into_iter()
        .map(|name| PermissionName::parse(name).expect("a declared use"))
}

/// The servers a workflow may call and read: those whose permissions n8n uses.
pub fn servers() -> BTreeSet<ServerSlug> {
    uses()
        .map(|permission| ServerSlug::parse(permission.namespace()).expect("a use's server"))
        .collect()
}

/// How long a call waits: `seconds`, or [`DEFAULT_WAIT`], at least a second and at most
/// the 24 hours a run lasts.
pub fn wait(seconds: Option<u64>) -> Duration {
    seconds
        .map_or(DEFAULT_WAIT, Duration::from_secs)
        .clamp(Duration::from_secs(1), RUN_TIMEOUT)
}

/// What the Veoveo Tool node posts.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BridgeCall {
    pub run_token: String,
    pub tool: String,
    #[serde(default)]
    pub arguments: Map<String, Value>,
    /// How long to wait for the tool, and for its Task when it runs as one.
    #[serde(default)]
    pub wait_seconds: Option<u64>,
}

/// What the Veoveo Tool node posts to read a resource.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BridgeRead {
    pub run_token: String,
    pub uri: String,
}

/// What the Veoveo Tool node receives: the tool's structured result, or its error.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeAnswer {
    pub is_error: bool,
    pub result: Value,
}

/// The tools a bridge offers the Veoveo Tool node's list, `GET /n8n/bridge/tools`, and on
/// a runner, which cannot list a person's tools, the servers and permissions it may call.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct BridgeTools {
    pub tools: Vec<ListedTool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub servers: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub permissions: Vec<String>,
}

/// One tool of the list: its Hub name, which the node stores, and what it does.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListedTool {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl BridgeTools {
    /// What a runner's bridge lists: the servers and permissions it may call.
    pub fn runner() -> Self {
        Self {
            tools: Vec::new(),
            servers: servers()
                .into_iter()
                .map(|server| server.to_string())
                .collect(),
            permissions: USES.into_iter().map(str::to_owned).collect(),
        }
    }
}

/// Why the bridge refused a call before it reached the Hub.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BridgeRefusal {
    #[error("{0} is not a tool of a server n8n may call")]
    UnknownTool(String),
    #[error("{0} is not a resource of a server n8n may read")]
    UnknownResource(String),
    #[error("the token is not a running run's")]
    NotARun,
    #[error("the run's Task has ended")]
    RunEnded,
    #[error("this server makes no calls to other servers")]
    NoCalls,
}

/// The bridge of the runner's one tenant.
#[derive(Clone)]
pub struct Bridge {
    runtime: TaskRuntime,
    runs: RunStore,
    tenant: veoveo_store::TenantId,
    calls: Option<ServerCalls>,
}

impl Bridge {
    pub fn new(
        runtime: TaskRuntime,
        runs: RunStore,
        tenant: veoveo_store::TenantId,
        calls: Option<ServerCalls>,
    ) -> Self {
        Self {
            runtime,
            runs,
            tenant,
            calls,
        }
    }

    /// Admit `call` and make it for its run's caller. A refusal names its reason; an
    /// answer carries the provider's result, an error result included.
    pub async fn call(
        &self,
        call: BridgeCall,
    ) -> Result<Result<BridgeAnswer, BridgeRefusal>, anyhow::Error> {
        let Some(name) = HubToolName::parse(&call.tool).ok().filter(|name| {
            name.parts()
                .is_ok_and(|(server, _)| servers().contains(&server))
        }) else {
            return Ok(Err(BridgeRefusal::UnknownTool(call.tool)));
        };
        let client = match self.run_client(&call.run_token).await? {
            Ok(client) => client,
            Err(refusal) => return Ok(Err(refusal)),
        };
        let answer = match client
            .call_tool(name, call.arguments)
            .timeout(wait(call.wait_seconds))
            .await
        {
            Ok(result) => BridgeAnswer {
                is_error: result.is_error == Some(true),
                result: result
                    .structured_content
                    .clone()
                    .unwrap_or_else(|| json!({"content": result.content})),
            },
            Err(error) => BridgeAnswer {
                is_error: true,
                result: json!({"error": error.to_string()}),
            },
        };
        Ok(Ok(answer))
    }

    /// Admit `read` and read the resource for its run's caller.
    pub async fn read(
        &self,
        read: BridgeRead,
    ) -> Result<Result<BridgeAnswer, BridgeRefusal>, anyhow::Error> {
        let Some((server, uri)) = provider_of(&read.uri) else {
            return Ok(Err(BridgeRefusal::UnknownResource(read.uri)));
        };
        let client = match self.run_client(&read.run_token).await? {
            Ok(client) => client,
            Err(refusal) => return Ok(Err(refusal)),
        };
        let read = tokio::time::timeout(READ_TIMEOUT, client.read_resource_from(&server, &uri))
            .await
            .unwrap_or(Err(veoveo_hub_sdk::client::CallError::Timeout(
                READ_TIMEOUT,
            )));
        Ok(Ok(match read {
            Ok(result) => BridgeAnswer {
                is_error: false,
                result: json!({"contents": result.contents}),
            },
            Err(error) => BridgeAnswer {
                is_error: true,
                result: json!({"error": error.to_string()}),
            },
        }))
    }

    /// The calls of the running run whose token `run_token` is, for its caller.
    async fn run_client(
        &self,
        run_token: &str,
    ) -> Result<Result<HubClient, BridgeRefusal>, anyhow::Error> {
        let Some(run) = self.runs.by_token(self.tenant, run_token).await? else {
            return Ok(Err(BridgeRefusal::NotARun));
        };
        let task_id = TaskId::from_uuid(run.task_id);
        let snapshot = match self.runtime.get(task_id).await? {
            Some(snapshot) if !snapshot.is_terminal() => snapshot,
            _ => return Ok(Err(BridgeRefusal::RunEnded)),
        };
        let Some(calls) = &self.calls else {
            return Ok(Err(BridgeRefusal::NoCalls));
        };
        Ok(Ok(calls.for_task(&snapshot)?))
    }
}

/// The server a resource address names by its scheme, when n8n may read it.
pub fn provider_of(uri: &str) -> Option<(ServerSlug, ResourceUri)> {
    let uri = ResourceUri::new(uri.to_owned()).ok()?;
    let scheme = url::Url::parse(uri.as_str()).ok()?.scheme().to_owned();
    let server = ServerSlug::parse(scheme).ok()?;
    servers().contains(&server).then_some((server, uri))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_uses_name_the_servers_a_workflow_may_call_and_how_long_it_waits() {
        assert_eq!(uses().count(), USES.len());
        assert_eq!(
            servers().iter().map(ServerSlug::as_str).collect::<Vec<_>>(),
            [
                "artifact",
                "embedding",
                "media",
                "repo",
                "sim",
                "thumb",
                "time",
                "usd"
            ]
        );
        assert!(
            USES.windows(2).all(|pair| pair[0] < pair[1]),
            "sorted, once each"
        );
        assert!(provider_of("artifact://artifacts/01").is_some());
        assert!(provider_of("console://computers").is_none());
        assert!(provider_of("not a uri").is_none());
        assert_eq!(wait(None), DEFAULT_WAIT);
        assert_eq!(wait(Some(0)), Duration::from_secs(1));
        assert_eq!(wait(Some(600)), Duration::from_secs(600));
        assert_eq!(wait(Some(u64::MAX)), RUN_TIMEOUT);
        let call: BridgeCall = serde_json::from_value(json!({
            "runToken": "t", "tool": "media__run", "arguments": {"model": "m"},
            "waitSeconds": 900
        }))
        .unwrap();
        assert_eq!(call.arguments["model"], "m");
        assert_eq!(call.wait_seconds, Some(900));
        let listed = serde_json::to_value(BridgeTools::runner()).unwrap();
        assert_eq!(listed["tools"], json!([]));
        assert_eq!(listed["servers"][2], "media");
        assert_eq!(listed["permissions"].as_array().unwrap().len(), USES.len());
    }
}

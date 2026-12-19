//! Rank a bounded, authorized snapshot of native workflow names.
use super::{N8nMcp, store_error};
use crate::contract::{N8nResource, workflow_types};
use crate::store::WorkflowIdentity;
use veoveo_hub_sdk::{
    hosting::{ClientContext, ToolError, hub_identity},
    knowledge::{
        KnowledgeCollection, KnowledgeHit, KnowledgeQuery, KnowledgeSearch, KnowledgeTypes,
        SearchContext, SnapshotDocument, Snippet, rank_snapshot,
    },
};
use veoveo_mcp_embedding::client::EmbeddingClient;
use veoveo_types::ResourceAddress as _;

pub(super) fn collection() -> KnowledgeCollection {
    KnowledgeCollection::parse("n8n.workflows").expect("workflow collection")
}
fn types() -> KnowledgeTypes {
    KnowledgeTypes::new(workflow_types()).expect("workflow classes")
}
fn documents(rows: &[WorkflowIdentity]) -> Result<Vec<SnapshotDocument>, ToolError> {
    rows.iter()
        .map(|row| {
            let name = row.workflow.as_str().to_owned();
            Ok(SnapshotDocument {
                hit: KnowledgeHit {
                    uri: N8nResource::Workflow(row.workflow.clone())
                        .to_uri()
                        .map_err(|_| {
                            rmcp::ErrorData::internal_error("invalid workflow address", None)
                        })?,
                    collection: collection(),
                    types: types(),
                    title: name.clone(),
                    snippet: Snippet::new(name.clone()),
                    modified_at: None,
                },
                text: name,
            })
        })
        .collect()
}
pub(super) struct WorkflowSearch;

impl KnowledgeSearch<N8nMcp> for WorkflowSearch {
    async fn search(
        &self,
        ctx: SearchContext<N8nMcp>,
        query: KnowledgeQuery,
    ) -> Result<Vec<KnowledgeHit>, ToolError> {
        let identity = hub_identity(&ctx.request)?;
        let tenant = ctx.domain.tenant(&identity)?;
        if !query.searches(&collection()) || !query.types.matches(&types()) {
            return Ok(vec![]);
        }
        let store = &ctx.domain.workflows;
        let snapshot = store.identities(tenant).await.map_err(store_error)?;
        let docs = documents(&snapshot)?;
        if docs.is_empty() {
            return Ok(vec![]);
        }
        let hits = rank_snapshot(&EmbeddingClient, &ctx.request.client()?, &query, docs)
            .await
            .map_err(|error| ToolError::Rejected(error.to_string()))?;
        if store.identities(tenant).await.map_err(store_error)? != snapshot {
            return Err(ToolError::Rejected(
                "applied workflows changed during search".into(),
            ));
        }
        Ok(hits)
    }
}

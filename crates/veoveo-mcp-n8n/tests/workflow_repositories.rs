//! A runner's start reads what the n8n repository admits and the linked repository's
//! instance and workflows before it contacts anything. The template and test repository
//! load all admitted node types when they name none. Optional files may be absent.
//! A disallowed node type fails startup with a message naming the type. The template's
//! network rules name n8n's program by its path in the image. Needs no database.
use std::path::{Path, PathBuf};

use veoveo_mcp_n8n::{instance::Admits, server::read_workflow_repository};

const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn admitted() -> PathBuf {
    Path::new(REPOSITORY).join("n8n/admitted.toml")
}

fn workflow_repository(root: &Path) -> anyhow::Result<veoveo_mcp_n8n::server::WorkflowRepository> {
    repository_under(&admitted(), root)
}

fn repository_under(
    admitted: &Path,
    root: &Path,
) -> anyhow::Result<veoveo_mcp_n8n::server::WorkflowRepository> {
    read_workflow_repository(
        admitted,
        &root.join("n8n/instance.toml"),
        &root.join("workflows"),
    )
}

fn names(repository: &veoveo_mcp_n8n::server::WorkflowRepository) -> Vec<String> {
    let mut names: Vec<_> = repository
        .files
        .iter()
        .map(|file| file.workflow.to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn the_template_and_test_repository_read_as_admitted() {
    let template =
        workflow_repository(&Path::new(REPOSITORY).join("templates/workflow-repository")).unwrap();
    assert_eq!(names(&template), ["hello-run", "hello-veoveo"]);
    assert_eq!(template.instance.tenant.as_str(), "reference");
    assert!(template.instance.credentials.is_empty());
    assert_eq!(template.admitted.nodes, Admits::All);
    assert_eq!(template.admitted.credentials, Admits::All);
    // Naming no node types, the template loads every one n8n ships but the excluded ones.
    assert!(template.instance.nodes.is_none());
    assert_eq!(template.instance.node_types(&template.admitted), None);
    let tests = workflow_repository(&Path::new(FIXTURES).join("workflow-repository")).unwrap();
    assert_eq!(
        names(&tests),
        ["http-bearer", "resolve-time", "slow-run", "undeclared-tool"]
    );
    assert_eq!(tests.instance.tenant.as_str(), "tenant-a");
    assert_eq!(tests.instance.node_types(&tests.admitted), None);
    // Its credentials' types are admitted though the repository names none.
    let types: Vec<&str> = tests
        .instance
        .credentials
        .iter()
        .map(|credential| credential.credential_type.as_str())
        .collect();
    assert_eq!(types, ["httpHeaderAuth", "httpBearerAuth"]);
}

#[test]
fn a_workflow_repository_without_optional_files_uses_what_is_admitted() {
    let bare = workflow_repository(&Path::new(FIXTURES).join("bare-workflow-repository")).unwrap();
    assert!(bare.files.is_empty());
    assert!(bare.instance.nodes.is_none());
    assert_eq!(bare.instance.node_types(&bare.admitted), None);
    assert!(bare.instance.credentials.is_empty());
    // Under a repository that lists node types, the same workflow repository loads that list.
    let narrow = repository_under(
        &narrow(),
        &Path::new(FIXTURES).join("bare-workflow-repository"),
    )
    .unwrap();
    assert_eq!(
        narrow
            .instance
            .node_types(&narrow.admitted)
            .map(|nodes| nodes.len()),
        Some(7)
    );
}

fn narrow() -> PathBuf {
    Path::new(FIXTURES).join("admitted-narrow.toml")
}

#[test]
fn a_node_type_the_repository_does_not_admit_stops_the_start() {
    // The repository's open admission admits the linked repository's HTTP Request node.
    let open =
        workflow_repository(&Path::new(FIXTURES).join("unadmitted-workflow-repository")).unwrap();
    assert_eq!(
        open.instance
            .node_types(&open.admitted)
            .map(|nodes| nodes.len()),
        Some(2)
    );
    let error = repository_under(
        &narrow(),
        &Path::new(FIXTURES).join("unadmitted-workflow-repository"),
    )
    .err()
    .expect("a workflow repository the repository does not admit");
    assert_eq!(
        error.to_string(),
        "the linked repository's n8n/instance.toml uses the node type n8n-nodes-base.httpRequest, which the \
         n8n repository's n8n/admitted.toml does not admit: ask its owners to admit it, or \
         stop using it"
    );
    // A workflow repository without its instance names no tenant, and does not start either.
    // Nor, under the listed repository, the test workflow repository's credential types.
    let error = repository_under(&narrow(), &Path::new(FIXTURES).join("workflow-repository"))
        .err()
        .expect("credential types the list does not admit");
    assert!(
        error.to_string().contains("is of type httpHeaderAuth"),
        "{error}"
    );
    let missing = workflow_repository(&Path::new(FIXTURES).join("no-such-workflow-repository"))
        .err()
        .expect("a workflow repository without n8n/instance.toml");
    assert!(
        missing.to_string().contains("n8n/instance.toml"),
        "{missing}"
    );
}

#[test]
fn the_templates_rules_name_n8n_s_program_by_its_image_path() {
    let policy = std::fs::read_to_string(
        Path::new(REPOSITORY).join("templates/workflow-repository/openshell/policy.yaml"),
    )
    .unwrap();
    let binaries: Vec<&str> = policy
        .lines()
        .filter_map(|line| line.trim_start_matches(['#', ' ']).strip_prefix("- path: "))
        .collect();
    assert_eq!(binaries, ["/usr/local/bin/node"]);
    // The repository's own image installs n8n's program there.
    let image =
        std::fs::read_to_string(Path::new(REPOSITORY).join("openshell/image/Dockerfile")).unwrap();
    assert!(image.contains("COPY --from=n8n /usr/bin/node /usr/local/bin/node"));
}

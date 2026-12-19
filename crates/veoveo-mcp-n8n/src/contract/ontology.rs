//! Vocabulary asserted by the native workflow and execution owners.
use veoveo_hub_sdk::ontology::VocabularyIri;

pub fn workflow_type() -> VocabularyIri {
    VocabularyIri::new("https://veoveo.ai/vocab/Workflow").expect("Workflow IRI")
}
pub fn workflow_types() -> Vec<VocabularyIri> {
    vec![
        VocabularyIri::new("http://www.w3.org/ns/prov#Entity").expect("PROV Entity"),
        workflow_type(),
    ]
}
pub fn execution_type() -> VocabularyIri {
    VocabularyIri::new("https://veoveo.ai/vocab/WorkflowExecution").expect("WorkflowExecution IRI")
}
pub fn execution_types() -> Vec<VocabularyIri> {
    vec![
        VocabularyIri::new("http://www.w3.org/ns/prov#Activity").expect("PROV Activity"),
        execution_type(),
    ]
}
pub fn workflow_reference() -> VocabularyIri {
    VocabularyIri::new("http://purl.org/dc/terms/references").expect("Dublin Core references")
}

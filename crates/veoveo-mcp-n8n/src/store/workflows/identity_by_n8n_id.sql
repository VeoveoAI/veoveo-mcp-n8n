SELECT workflow, n8n_workflow_id, file_sha256
FROM n8n.applied_workflow
WHERE tenant = $1 AND n8n_workflow_id = $2

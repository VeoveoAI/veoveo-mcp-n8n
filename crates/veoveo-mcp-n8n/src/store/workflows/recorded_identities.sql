-- Only the applied workflow identities, in name order, with the same tenant bound.
SELECT workflow, n8n_workflow_id, file_sha256
FROM n8n.applied_workflow
WHERE tenant = $1
ORDER BY workflow
LIMIT $2

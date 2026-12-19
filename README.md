# veoveo-mcp-n8n

A Veoveo MCP server that runs n8n workflows from linked Lore repositories. A branch of
this repository holds links at its top level. The Hub runs one runner per link, with
n8n beside the server in the factory sandbox. The server applies the linked repository's workflows, runs them as
durable Tasks through the Hub and serves their executions, its status and an overview
App. n8n stays contained: it reaches nothing except through OpenShell's proxy or through
the server and the Hub. The runner's overview is a sandboxed App at
`/apps/n8n/overview` on the Hub's public host. People edit in their own Computer at
`/computer/apps/n8n/`, through its admitted program mount.

The design is in [crates/veoveo-mcp-n8n/DESIGN.md](crates/veoveo-mcp-n8n/DESIGN.md).

| Path | Holds |
|---|---|
| `crates/veoveo-mcp-n8n/` | The server, and `veoveo-n8n-computer`, n8n in a person's own Computer |
| `nodes/n8n-nodes-veoveo/` | The Veoveo nodes for n8n: Veoveo Trigger, Veoveo Result and Veoveo Tool |
| `n8n/admitted.toml` | The node and credential types any workflow repository may use: `"all"` of each here, every type n8n ships but the always-excluded nodes, or a list |
| `templates/workflow-repository/` | The template of a workflow repository: `workflows/`, `n8n/instance.toml`, which names no node types and so uses every one admitted, `openshell/providers.yaml` and `openshell/policy.yaml` |
| `openshell/` | The factory layout |

## Troubleshooting a link runner that fails to start

Factory first checks out the n8n program at `/sandbox/src`, then the linked repository's workflows at
`/sandbox/link`. Each checkout uses its own repository grant. If the program checkout
exists and the linked checkout reports `Repository not found`, check the linked repository's tracked
repository ID and the Lore client mounted from the factory template.

After updating the template, a push that changes this repository's own files makes
Factory apply it to all linked repository runners. Check each runner's serving revision in
Console, then execute a workflow to verify that it can read the linked repository's files.

## License

Apache-2.0. See [LICENSE](LICENSE). n8n itself is licensed by n8n under its own terms;
this repository does not include it.

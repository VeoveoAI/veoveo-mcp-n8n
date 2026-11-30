'use strict';
// The Veoveo Tool calls a tool of another Veoveo server for the run's caller, or reads one of
// its resources, through the server's bridge on loopback, with the run's token. The bridge
// admits only servers the n8n server declares uses for and only a running run's token, and
// the Hub decides each tool and resource; this node holds no other logic. In a person's
// own Computer no run starts the workflow: veoveo-n8n-computer names its own bridge and
// token in n8n's environment, and the call acts as the Computer's owner. The Tool list is
// the tools the bridge in n8n's environment lists: none on a runner, which cannot list a
// person's tools, or in a Computer the tools the Hub lists to its owner. The node stores the
// tool's Hub name, as before. A call waits as long as Wait asks, for the tool's Task too
// when it runs as one.

function runOf(value) {
	if (typeof value === 'string') {
		try {
			return JSON.parse(value);
		} catch {
			return null;
		}
	}
	return value && typeof value === 'object' ? value : null;
}

// The Computer's bridge, when n8n runs in a person's own Computer.
function computerRun() {
	const bridgeUrl = process.env.VEOVEO_BRIDGE_URL;
	const runToken = process.env.VEOVEO_BRIDGE_TOKEN;
	return bridgeUrl && runToken ? { runToken, bridgeUrl } : null;
}

// The tools the bridge in n8n's environment lists, `{bridge}/../tools`.
async function bridgeTools(context) {
	const bridgeUrl = process.env.VEOVEO_BRIDGE_URL;
	if (!bridgeUrl) {
		return [];
	}
	const token = process.env.VEOVEO_BRIDGE_TOKEN;
	const listed = await context.helpers.httpRequest({
		method: 'GET',
		url: new URL('tools', bridgeUrl).toString(),
		headers: token ? { authorization: `Bearer ${token}` } : {},
		json: true,
	});
	return (listed.tools || []).map((tool) => ({
		name: tool.name,
		value: tool.name,
		description: tool.description,
	}));
}

// A read's item: the resource's one JSON text content, or else its contents as served.
function readItem(result) {
	const contents = (result && result.contents) || [];
	if (contents.length === 1 && typeof contents[0].text === 'string') {
		const content = contents[0];
		if (!content.mimeType || content.mimeType === 'application/json') {
			try {
				const parsed = JSON.parse(content.text);
				if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
					return parsed;
				}
			} catch {
				// Not JSON: the contents as served.
			}
		}
	}
	return { contents };
}

function objectOf(value) {
	if (typeof value === 'string') {
		const parsed = value.trim() === '' ? {} : JSON.parse(value);
		return parsed && typeof parsed === 'object' && !Array.isArray(parsed) ? parsed : {};
	}
	return value && typeof value === 'object' && !Array.isArray(value) ? value : {};
}

class VeoveoTool {
	constructor() {
		this.description = {
			displayName: 'Veoveo Tool',
			name: 'veoveoTool',
			icon: 'fa:plug',
			group: ['transform'],
			version: 1,
			description: "Calls another Veoveo server's tool, or reads its resource, for the run's caller",
			defaults: { name: 'Veoveo Tool' },
			inputs: ['main'],
			outputs: ['main'],
			properties: [
				{
					displayName: 'Operation',
					name: 'operation',
					type: 'options',
					noDataExpression: true,
					options: [
						{ name: 'Call a Tool', value: 'call', action: 'Call a tool' },
						{ name: 'Read a Resource', value: 'read', action: 'Read a resource' },
					],
					default: 'call',
				},
				{
					displayName: 'Tool Name or ID',
					name: 'tool',
					type: 'options',
					typeOptions: { loadOptionsMethod: 'tools' },
					default: '',
					required: true,
					displayOptions: { show: { operation: ['call'] } },
					description:
						'The tool\'s name through the Hub, {server}__{tool}. Choose from the list, or specify a name using an <a href="https://docs.n8n.io/code/expressions/">expression</a>.',
				},
				{
					displayName: 'Arguments',
					name: 'arguments',
					type: 'json',
					default: '{}',
					displayOptions: { show: { operation: ['call'] } },
					description: "The tool's arguments, a JSON object",
				},
				{
					displayName: 'Wait (Seconds)',
					name: 'waitSeconds',
					type: 'number',
					typeOptions: { minValue: 1, maxValue: 86400 },
					default: 120,
					displayOptions: { show: { operation: ['call'] } },
					description:
						"How long to wait for the tool, and for its Task when it runs as one, such as a model's run. A Task still running when the wait ends keeps running among the person's Tasks.",
				},
				{
					displayName: 'Resource Address',
					name: 'uri',
					type: 'string',
					default: '',
					required: true,
					displayOptions: { show: { operation: ['read'] } },
					placeholder: 'artifact://artifacts/{id}',
					description: "The resource's address; its scheme names its server",
				},
				{
					displayName: 'Run',
					name: 'run',
					type: 'json',
					default: '={{ $("Veoveo Trigger").first().json.veoveo }}',
					description: 'The run, as the Veoveo Trigger emitted it',
				},
			],
		};
	}

	methods = {
		loadOptions: {
			async tools() {
				return await bridgeTools(this);
			},
		},
	};

	async execute() {
		const items = this.getInputData();
		const output = [];
		for (let index = 0; index < items.length; index++) {
			let run = null;
			try {
				run = runOf(this.getNodeParameter('run', index));
			} catch {
				// A workflow without a Veoveo Trigger names no run.
			}
			if (!run || !run.runToken || !run.bridgeUrl) {
				run = computerRun();
			}
			if (!run) {
				throw new Error('The Veoveo Tool runs only in a run that a Veoveo Trigger started, or in your Computer');
			}
			const operation = this.getNodeParameter('operation', index, 'call');
			const request =
				operation === 'read'
					? {
							url: new URL('reads', run.bridgeUrl).toString(),
							body: { runToken: run.runToken, uri: this.getNodeParameter('uri', index) },
						}
					: {
							url: run.bridgeUrl,
							body: {
								runToken: run.runToken,
								tool: this.getNodeParameter('tool', index),
								arguments: objectOf(this.getNodeParameter('arguments', index)),
								waitSeconds: this.getNodeParameter('waitSeconds', index, 120),
							},
						};
			const response = await this.helpers.httpRequest({
				method: 'POST',
				...request,
				json: true,
				returnFullResponse: true,
				ignoreHttpStatusErrors: true,
				// The bridge bounds the wait; the request outlasts it.
				timeout: 0,
			});
			const body = response.body || {};
			if (response.statusCode !== 200 || body.isError) {
				const reason = body.error || JSON.stringify(body.result || body);
				if (this.continueOnFail()) {
					output.push({ json: { error: reason }, pairedItem: { item: index } });
					continue;
				}
				throw new Error(`The bridge refused or the tool failed: ${reason}`);
			}
			const json = operation === 'read' ? readItem(body.result) : body.result;
			output.push({ json, pairedItem: { item: index } });
		}
		return [output];
	}
}

module.exports = { VeoveoTool };

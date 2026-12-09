<!-- The agent's trust text and its exact rules, each with its reach (UX-DR28): they show before a token exists and before the command. -->
<script lang="ts">
	import { agentInstall as words, ruleLine } from '$lib/messages/catalogue';
	import rules from './agent-rbac.json';

	/** A Kubernetes PolicyRule, with `scope`: a ClusterRole (`cluster`) or a Role of the agent's namespace. */
	type Rule = {
		scope: 'cluster' | 'namespace';
		apiGroups: string[];
		resources: string[];
		verbs: string[];
		resourceNames?: string[];
	};

	/** `apps/replicasets`; a core resource without a group. */
	const resource = (group: string, name: string) => (group ? `${group}/${name}` : name);
	const lines = (rules as Rule[]).flatMap((rule) =>
		rule.apiGroups.flatMap((group) =>
			rule.resources.map((name) =>
				ruleLine(rule.verbs, resource(group, name), rule.scope, rule.resourceNames)
			)
		)
	);
</script>

<div class="flex flex-col gap-2" data-agent-rules>
	<p class="text-14 font-medium">{words.trust}</p>
	<p class="text-14 text-text-2">{words.rules}</p>
	<ul class="flex flex-col gap-0.5 font-mono text-12">
		{#each lines as line (line)}
			<li>{line}</li>
		{/each}
	</ul>
</div>

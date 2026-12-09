{{/* Name of every agent object: <release>-agent, or the release name when it names the agent
already (the one-liner's release `armoury-agent`). */}}
{{- define "agent.fullname" -}}
{{- if contains "agent" .Release.Name -}}
{{- .Release.Name | trunc 63 | trimSuffix "-" -}}
{{- else -}}
{{- printf "%s-agent" .Release.Name | trunc 63 | trimSuffix "-" -}}
{{- end -}}
{{- end -}}

{{- define "agent.selectorLabels" -}}
app.kubernetes.io/name: armoury-agent
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end -}}

{{- define "agent.labels" -}}
{{ include "agent.selectorLabels" . }}
app.kubernetes.io/part-of: armoury
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version }}
{{- end -}}

{{/* The image by digest; rendering fails without one, so nothing floats. */}}
{{- define "agent.image" -}}
{{- $ref := required "agent.image.ref is required (repository@sha256:<digest>)" .Values.image.ref -}}
{{- if not (contains "@sha256:" $ref) -}}
{{- fail (printf "agent.image.ref must be pinned by digest, got %q" $ref) -}}
{{- end -}}
{{- $ref -}}
{{- end -}}

{{/* The one Secret that the agent writes: its key, its certificate and the CA. The chart makes it;
a new name, so it never meets the agent-made Secret of Story 3.1 (`<release>-agent-identity`). */}}
{{- define "agent.identitySecret" -}}
{{- printf "%s-credentials" (include "agent.fullname" .) | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{/* `cluster` or `namespace`; any other value, also an empty one, refuses the render, so a typo
never widens the rights. `values.yaml` holds the default. */}}
{{- define "agent.watchScope" -}}
{{- $scope := .Values.watch.scope | toString -}}
{{- if not (has $scope (list "cluster" "namespace")) -}}
{{- fail (printf "agent.watch.scope must be cluster or namespace, got %q" $scope) -}}
{{- end -}}
{{- $scope -}}
{{- end -}}

{{/* The workload reads: the cluster-wide name is `<namespace>:<fullname>-workloads` (RBAC names
allow a colon and 253 characters; a namespace holds no colon), so two installs never share one. */}}
{{- define "agent.workloadsRole" -}}
{{- if eq (include "agent.watchScope" .) "cluster" -}}
{{- printf "%s:%s-workloads" .Release.Namespace (include "agent.fullname" .) -}}
{{- else -}}
{{- printf "%s-workloads" (include "agent.fullname" .) | trunc 63 | trimSuffix "-" -}}
{{- end -}}
{{- end -}}

{{/* The Secret with the enrollment token; rendered only when a token is set. */}}
{{- define "agent.enrollmentSecret" -}}
{{- printf "%s-enrollment" (include "agent.fullname" .) | trunc 63 | trimSuffix "-" -}}
{{- end -}}

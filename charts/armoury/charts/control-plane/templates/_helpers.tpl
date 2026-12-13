{{/* Name of every control-plane object: <release>-control-plane. */}}
{{- define "control-plane.fullname" -}}
{{- printf "%s-control-plane" .Release.Name | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{- define "control-plane.selectorLabels" -}}
app.kubernetes.io/name: armoury-control-plane
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end -}}

{{- define "control-plane.labels" -}}
{{ include "control-plane.selectorLabels" . }}
app.kubernetes.io/part-of: armoury
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version }}
{{- end -}}

{{/* The image by digest; rendering fails without one, so nothing floats. */}}
{{- define "control-plane.image" -}}
{{- $ref := required "control-plane.image.ref is required (repository@sha256:<digest>)" .Values.image.ref -}}
{{- if not (contains "@sha256:" $ref) -}}
{{- fail (printf "control-plane.image.ref must be pinned by digest, got %q" $ref) -}}
{{- end -}}
{{- $ref -}}
{{- end -}}

{{/* The agent port's Service name; short, see agent-service.yaml. */}}
{{- define "control-plane.agentServiceName" -}}
{{- printf "%s-agent-port" .Release.Name | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{/* The address of the install one-liner: `agentPort.address`; else the passthrough Ingress host on
443 (DW-127); else the in-cluster Service, which only an agent in the same cluster can dial. */}}
{{- define "control-plane.agentAddress" -}}
{{- if .Values.agentPort.address -}}
{{- .Values.agentPort.address -}}
{{- else if and .Values.agentPort.ingress.enabled .Values.agentPort.ingress.host -}}
{{- printf "%s:443" .Values.agentPort.ingress.host -}}
{{- else -}}
{{- printf "%s.%s.svc:%v" (include "control-plane.agentServiceName" .) .Release.Namespace .Values.agentPort.port -}}
{{- end -}}
{{- end -}}

{{/* The Secret of the checkpoint signing key: the operator's (cosign `k8s://` layout), else the generated one. */}}
{{- define "control-plane.signingSecret" -}}
{{- .Values.signing.existingSecret | default (printf "%s-signing-key" .Release.Name | trunc 63 | trimSuffix "-") -}}
{{- end -}}

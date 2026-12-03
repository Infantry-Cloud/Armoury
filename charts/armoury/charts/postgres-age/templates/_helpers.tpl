{{/* Name of every bundled Postgres object: <release>-postgres-age (the database host). */}}
{{- define "postgresAge.fullname" -}}
{{- printf "%s-postgres-age" .Release.Name | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{/* Global name: the umbrella's egress policy selects these Pods. */}}
{{- define "armoury.postgresAge.selectorLabels" -}}
app.kubernetes.io/name: armoury-postgres-age
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end -}}

{{- define "postgresAge.labels" -}}
{{ include "armoury.postgresAge.selectorLabels" . }}
app.kubernetes.io/component: database
app.kubernetes.io/part-of: armoury
app.kubernetes.io/managed-by: {{ .Release.Service }}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version }}
{{- end -}}

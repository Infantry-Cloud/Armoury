{{/* <release>-seaweedfs (the object store host); at most 52 characters for the controller-revision-hash label. */}}
{{- define "seaweedfs.fullname" -}}
{{- printf "%s-seaweedfs" (.Release.Name | trunc 42 | trimSuffix "-") -}}
{{- end -}}

{{/* Global name: the umbrella's egress policy selects these Pods. */}}
{{- define "armoury.seaweedfs.selectorLabels" -}}
app.kubernetes.io/name: armoury-seaweedfs
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end -}}

{{- define "seaweedfs.labels" -}}
{{ include "armoury.seaweedfs.selectorLabels" . }}
app.kubernetes.io/component: object-store
app.kubernetes.io/part-of: armoury
app.kubernetes.io/managed-by: {{ .Release.Service }}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version }}
{{- end -}}

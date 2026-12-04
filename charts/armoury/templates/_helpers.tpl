{{/* Labels of the umbrella's own objects. */}}
{{- define "armoury.labels" -}}
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/part-of: armoury
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version }}
{{- end -}}

{{/* The Pods that run the `armoury` binary (Deployment, migration Job, maintenance CronJob); the egress policy
selects them. */}}
{{- define "armoury.binaryPodLabels" -}}
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/component: control-plane
{{- end -}}

{{/* The Pods that use the object store (control plane, migration Job); the object store ingress policy admits
only them, so the maintenance CronJob, which also runs the binary, does not get this label. */}}
{{- define "armoury.objectStoreClientLabel" -}}
armoury.infantry.cloud/object-store-client: "true"
{{- end -}}

{{/* The control-plane image by digest, also for the migration Job. */}}
{{- define "armoury.controlPlaneImage" -}}
{{- $ref := required "control-plane.image.ref is required (repository@sha256:<digest>)" (index .Values "control-plane" "image" "ref") -}}
{{- if not (contains "@sha256:" $ref) -}}
{{- fail (printf "control-plane.image.ref must be pinned by digest, got %q" $ref) -}}
{{- end -}}
{{- $ref -}}
{{- end -}}

{{/* Non-secret settings as YAML (string values). The database login is the application login. */}}
{{- define "armoury.settings" -}}
{{- $db := .Values.global.postgres.external -}}
{{- $s3 := .Values.global.objectStore.external -}}
{{- $bundledDb := include "armoury.postgres.bundled" . -}}
ARMOURY_DB_HOST: {{ include "armoury.postgres.host" . | quote }}
ARMOURY_DB_PORT: {{ ternary 5432 $db.port (empty $db.host) | toString | quote }}
ARMOURY_DB_NAME: {{ ternary "armoury" $db.database (not (empty $bundledDb)) | quote }}
ARMOURY_DB_USER: {{ include "armoury.postgres.appUser" . | quote }}
ARMOURY_DB_SSLMODE: {{ ternary "disable" $db.sslMode (not (empty $bundledDb)) | quote }}
ARMOURY_S3_ENDPOINT: {{ include "armoury.objectStore.endpoint" . | quote }}
ARMOURY_S3_BUCKET: {{ $s3.bucket | quote }}
ARMOURY_S3_REGION: {{ $s3.region | quote }}
ARMOURY_S3_PATH_STYLE: {{ ternary true $s3.pathStyle (empty $s3.endpoint) | toString | quote }}
ARMOURY_AIR_GAPPED: {{ .Values.airGapped | toString | quote }}
{{- if $bundledDb }}
ARMOURY_DB_VOLUME_CLAIM: {{ include "armoury.postgres.volumeClaim" . | quote }}
{{- else if $db.budget }}
ARMOURY_DB_BUDGET: {{ $db.budget | toString | quote }}
{{- end }}
ARMOURY_DB_HEADROOM_WARN_PERCENT: {{ .Values.storage.headroomWarningPercent | toString | quote }}
{{- with .Values.global.auth }}
ARMOURY_BOOTSTRAP_ADMIN_USERNAME: {{ .bootstrapAdmin.username | quote }}
ARMOURY_SESSION_IDLE_TIMEOUT: {{ .session.idleTimeout | quote }}
ARMOURY_SESSION_MAX_LIFETIME: {{ .session.maxLifetime | quote }}
ARMOURY_SIGN_IN_USERNAME_FAILURES: {{ .signInLimits.usernameFailures | int64 | toString | quote }}
ARMOURY_SIGN_IN_USERNAME_WINDOW: {{ .signInLimits.usernameWindow | quote }}
ARMOURY_SIGN_IN_USERNAME_BLOCK: {{ .signInLimits.usernameBlock | quote }}
ARMOURY_SIGN_IN_ADDRESS_ATTEMPTS: {{ .signInLimits.addressAttempts | int64 | toString | quote }}
ARMOURY_SIGN_IN_ADDRESS_WINDOW: {{ .signInLimits.addressWindow | quote }}
{{- with .oidc }}
{{- if .issuer }}
ARMOURY_OIDC_ISSUER: {{ .issuer | quote }}
ARMOURY_OIDC_CLIENT_ID: {{ required "global.auth.oidc.clientId is required with global.auth.oidc.issuer" .clientId | quote }}
ARMOURY_OIDC_REDIRECT_URL: {{ required "global.auth.oidc.redirectUrl is required with global.auth.oidc.issuer" .redirectUrl | quote }}
ARMOURY_OIDC_SCOPES: {{ join " " .scopes | quote }}
ARMOURY_OIDC_USERNAME_CLAIM: {{ .usernameClaim | quote }}
ARMOURY_OIDC_ROLE_CLAIM: {{ .roleClaim | quote }}
ARMOURY_OIDC_ROLES: {{ .roles | toJson | quote }}
{{- end }}
{{- end }}
{{- end }}
{{- end -}}

{{/* networkPolicy.enabled when set to true or false, otherwise airGapped. */}}
{{- define "armoury.networkPolicyEnabled" -}}
{{- $enabled := .Values.networkPolicy.enabled -}}
{{- if or (kindIs "bool" $enabled) (has (toString $enabled) (list "true" "false")) -}}
{{- if eq (toString $enabled) "true" }}true{{ end -}}
{{- else if eq (toString .Values.airGapped) "true" -}}
true
{{- end -}}
{{- end -}}
